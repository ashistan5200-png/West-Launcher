//! Services (browse): Keşfet'in ağ işleri (etiketler, proje ayrıntısı, görseller, kurulum). Paket H.

use crate::i18n::{tr, trf};
use super::Services;
use crate::App;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};
use std::sync::Arc;
use west_core::content::{Kind, Source};
use west_core::instance::{Instance, Loader, LoaderKind, NewInstance};

/// Kurulacak projenin kimliği ve uyumluluk bilgisi (kart ya da ayrıntı penceresinden)
#[derive(Clone, Debug)]
pub struct Pending {
    pub id: String,
    pub title: String,
    pub kind: Kind,
    pub source: Source,
    pub versions: Vec<String>,
    pub loaders: Vec<String>,
}

pub type InstallOutcome = Result<(Option<Instance>, west_core::content::install::InstallReport), String>;

/// Ağdan inen resmi arka planda çözer; en uzun kenar `max` pikseli aşmaz
fn decode(bytes: &[u8], max: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = image::load_from_memory(bytes).ok()?;
    let img = if img.width() > max || img.height() > max { img.thumbnail(max, max) } else { img };
    let rgba = img.to_rgba8();
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(rgba.as_raw(), rgba.width(), rgba.height()))
}

impl Services {
    /// Modrinth etiketleri (kategoriler, oyun sürümleri)
    pub fn tags(&self) {
        self.arun(
            |state, _| async move { west_core::commands::content::content_tags(state).await.map_err(|e| e.to_string()) },
            |a, r| crate::browse::tags_loaded(a, r),
        );
    }

    /// Proje ayrıntısı ve sürüm listesi birlikte gelir
    pub fn project(&self, id: String) {
        self.arun(
            move |state, _| async move {
                let (p, v) = tokio::join!(
                    west_core::commands::content::content_project(state, id.clone()),
                    west_core::commands::content::content_versions(state, id.clone())
                );
                match p {
                    Ok(p) => Ok((id, p, v.unwrap_or(serde_json::Value::Null))),
                    Err(e) => Err((id, e.to_string())),
                }
            },
            |a, r| crate::browse::project_loaded(a, r),
        );
    }

    /// Her adres için resmi indirip çözer; hazır olan her resim arayüz iş parçacığında `done(app, sıra, resim)` ile gelir
    pub fn images(&self, urls: Vec<String>, max: u32, done: Arc<dyn Fn(&App, usize, Image) + Send + Sync>) {
        // Aynı anda en fazla 6 resim iner; yalnızca https adresleri alınır
        static LIMIT: std::sync::OnceLock<Arc<tokio::sync::Semaphore>> = std::sync::OnceLock::new();
        let limit = LIMIT.get_or_init(|| Arc::new(tokio::sync::Semaphore::new(6))).clone();
        for (i, url) in urls.into_iter().enumerate() {
            if !url.starts_with("https://") {
                continue;
            }
            let (client, ui, done, limit) = (self.state.http.client.clone(), self.ui.clone(), done.clone(), limit.clone());
            self.rt.spawn(async move {
                let Ok(_permit) = limit.acquire_owned().await else { return };
                let Ok(resp) = client.get(&url).send().await else { return };
                let Ok(resp) = resp.error_for_status() else { return };
                if resp.content_length().is_some_and(|n| n > 12_000_000) {
                    return;
                }
                let Ok(bytes) = resp.bytes().await else { return };
                let Ok(Some(buf)) = tokio::task::spawn_blocking(move || decode(&bytes, max)).await else { return };
                let _ = ui.upgrade_in_event_loop(move |a| done(&a, i, Image::from_rgba8(buf)));
            });
        }
    }

    /// Kurulu içerik listesi (hedef instance için "Kurulu" rozeti)
    pub fn installed_ids(&self, instance_id: &str) -> std::collections::HashSet<String> {
        west_core::commands::content::installed_content(self.state, instance_id.to_string()).into_iter().map(|c| c.project_id).collect()
    }

    pub fn precheck(&self, instance_id: String, p: Pending, done: impl FnOnce(&App, Option<west_core::features::Precheck>) + Send + 'static) {
        self.arun(
            move |state, _| async move { west_core::commands::features::install_precheck(state, instance_id, p.id, p.title).await.ok() },
            done,
        );
    }

    /// Projeyi kurar. `instance_id` boşsa ve `create` doluysa önce yeni instance oluşturulur; modpack her zaman yeni instance'tır
    pub fn install(&self, instance_id: Option<String>, p: Pending, create: bool, done: impl FnOnce(&App, InstallOutcome) + Send + 'static) {
        self.arun(
            move |state, app| async move {
                use west_core::commands::{content, instance, versions};
                if p.kind == Kind::Modpack {
                    let inst = content::install_modpack(app, state, p.source, p.id.clone()).await.map_err(|e| e.to_string())?;
                    let rep = west_core::content::install::InstallReport { installed: vec![], skipped: vec![], warnings: vec![] };
                    return Ok((Some(inst), rep));
                }
                let (id, created) = if create {
                    let mc = latest_release(&p.versions).ok_or_else(|| tr("Uyumlu Minecraft sürümü bulunamadı"))?;
                    let kind = match p.kind {
                        Kind::Mod | Kind::Shader => ["fabric", "neoforge", "forge", "quilt"].iter().find(|l| p.loaders.iter().any(|x| x == *l)).map(|l| super::detail::loader_kind(l)).unwrap_or(if p.kind == Kind::Shader { LoaderKind::Fabric } else { LoaderKind::Vanilla }),
                        _ => LoaderKind::Vanilla,
                    };
                    let version = if kind == LoaderKind::Vanilla {
                        None
                    } else {
                        let v = versions::list_loader_versions(state, kind, mc.clone()).await.map_err(|e| e.to_string())?;
                        Some(v.iter().find(|x| x.stable).or_else(|| v.first()).map(|x| x.version.clone()).ok_or_else(|| trf("{0} için bu yükleyici sürümü yok", &[&mc]))?)
                    };
                    let inst = instance::create_instance(state, NewInstance { name: p.title.clone(), mc_version: mc, loader: Loader { kind, version }, icon: None, group: None }).map_err(|e| e.to_string())?;
                    (inst.id.clone(), Some(inst))
                } else {
                    (instance_id.ok_or_else(|| tr("Hedef instance yok"))?, None)
                };
                let rep = content::install_content(app, state, id, p.source, p.id, p.kind).await.map_err(|e| e.to_string())?;
                Ok((created, rep))
            },
            done,
        );
    }
}

/// Modrinth sürüm listesinden en yeni kararlı Minecraft sürümü ("1.21.4"; snapshot ve ön sürümler atlanır)
pub fn latest_release(versions: &[String]) -> Option<String> {
    let is_rel = |v: &&String| {
        let parts: Vec<&str> = v.split('.').collect();
        (2..=3).contains(&parts.len()) && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
    };
    let key = |v: &String| -> Vec<u32> { v.split('.').map(|p| p.parse().unwrap_or(0)).collect() };
    versions.iter().filter(is_rel).max_by_key(|v| key(v)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_newest_release() {
        let v: Vec<String> = ["1.20.1", "1.21", "1.21.4", "26.2", "1.21.5-rc1", "24w10a"].iter().map(|s| s.to_string()).collect();
        assert_eq!(latest_release(&v).as_deref(), Some("26.2"));
        assert_eq!(latest_release(&["1.9".into(), "1.10".into()]).as_deref(), Some("1.10"));
        assert_eq!(latest_release(&["24w10a".into()]), None);
    }
}
