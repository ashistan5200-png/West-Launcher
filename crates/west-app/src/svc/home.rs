//! Services (home): öne çıkan modpack'ler, son oturum raporu ve FPS paketi. Paket I.

use super::Services;
use crate::App;
use west_core::content::{ContentHit, Kind, SearchQuery, Source};
use west_core::features::{FpsItem, PerfReport};

impl Services {
    /// Son oturum raporu (yalnızca diskten okur; arka plan iş parçacığında çağır)
    pub fn home_perf(&self, instance_id: &str) -> Option<PerfReport> {
        west_core::commands::features::perf_report(self.state, instance_id.to_string()).ok()
    }

    /// Modrinth'te en çok indirilen 4 modpack
    pub fn home_packs(&self, done: impl FnOnce(&App, Vec<ContentHit>) + Send + 'static) {
        self.arun(
            |state, _| async move {
                let q = SearchQuery {
                    kind: Some(Kind::Modpack),
                    sort: Some("downloads".into()),
                    limit: Some(4),
                    sources: Some(vec![Source::Modrinth]),
                    ..Default::default()
                };
                west_core::commands::content::search_content(state, q).await.map(|r| r.hits).unwrap_or_default()
            },
            done,
        );
    }

    pub fn home_fps_plan(&self, instance_id: String, done: impl FnOnce(&App, Result<Vec<FpsItem>, String>) + Send + 'static) {
        self.arun(
            move |state, _| async move { west_core::commands::features::fps_plan(state, instance_id).await.map_err(|e| e.to_string()) },
            done,
        );
    }

    /// Seçilen performans modlarını kurar; sonuç: kurulan dosya sayısı
    pub fn home_fps_install(&self, instance_id: String, slugs: Vec<String>, done: impl FnOnce(&App, Result<usize, String>) + Send + 'static) {
        self.arun(
            move |state, app| async move {
                west_core::commands::features::fps_install(app, state, instance_id, slugs).await.map(|r| r.installed.len()).map_err(|e| e.to_string())
            },
            done,
        );
    }

    /// Kayıtlı sunucuları paralel yoklar (en fazla 6 sn); sonuç adres sırasıyla gelir
    pub fn home_probe(&self, addrs: Vec<String>, done: impl FnOnce(&App, Vec<Option<west_core::features::ServerProbe>>) + Send + 'static) {
        self.arun(
            move |_, _| async move {
                let tasks: Vec<_> = addrs.into_iter().map(|a| tokio::spawn(async move { west_core::features::probe(&a).await.ok() })).collect();
                let mut out = Vec::new();
                for t in tasks {
                    out.push(t.await.ok().flatten());
                }
                out
            },
            done,
        );
    }

    /// Paketin güncellemesi olan etkin içeriklerinin kimlikleri (önbellekten)
    pub fn home_updates(&self, id: String, done: impl FnOnce(&App, Vec<String>) + Send + 'static) {
        self.arun(
            move |state, _| async move {
                west_core::commands::content::list_content(state, id)
                    .await
                    .map(|c| c.into_iter().filter(|x| x.update.is_some() && x.enabled).map(|x| x.id).collect())
                    .unwrap_or_default()
            },
            done,
        );
    }

    pub fn home_update_all(&self, id: String, ids: Vec<String>, done: impl FnOnce(&App, Result<(), String>) + Send + 'static) {
        self.arun(
            move |state, app| async move { west_core::commands::content::update_content(app, state, id, ids).await.map(|_| ()).map_err(|e| e.to_string()) },
            done,
        );
    }

    /// Paket simgesi ve kapağı (arka plan iş parçacığında)
    pub fn home_hero_images(id: &str) -> (Option<image::RgbaImage>, Option<image::RgbaImage>) {
        let paths = west_core::paths::Paths::new(west_core::paths::Paths::default_root());
        let Ok(inst) = west_core::instance::InstanceManager::new(&paths).get(id) else { return (None, None) };
        (super::detail::load_img(&inst.icon, 256), super::detail::load_img(&inst.banner, 1280))
    }
}
