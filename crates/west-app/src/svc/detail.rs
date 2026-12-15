//! Services (detail): paket ayrıntı sayfası ve paket işlemleri (Paket G).
//! Disk ve ağ işleri arka planda yürür; sonuç `upgrade_in_event_loop` ile arayüze döner.

use super::Services;
use crate::i18n::{tr, trf};
use crate::App;
use west_core::content::datapacks::DataPack;
use west_core::content::manage::{ContentFile, FileEntry, LogFile, World, WorldBackup};
use west_core::instance::{Instance, LoaderKind};
use west_core::state::AppState;

/// Sayfa açılırken tek seferde okunan her şey
pub struct Loaded {
    pub inst: Instance,
    pub files: Vec<ContentFile>,
    pub worlds: Vec<World>,
    pub backups: Vec<WorldBackup>,
    pub logs: Vec<LogFile>,
    pub size: u64,
    pub comp: Option<west_core::commands::launch::CompanionInfo>,
    pub icon: Option<image::RgbaImage>,
    pub banner: Option<image::RgbaImage>,
}

/// Paket simgesi / kapağı: diskten çözer ve küçültür (arka planda çağrılır)
pub(crate) fn load_img(path: &Option<String>, max: u32) -> Option<image::RgbaImage> {
    let img = image::open(path.as_ref()?).ok()?;
    let img = if img.width() > max || img.height() > max { img.resize(max, max, image::imageops::FilterType::Triangle) } else { img };
    Some(img.to_rgba8())
}

/// Ayarlar sekmesinden gelen alanlar
pub struct Edits {
    pub name: String,
    pub mc: String,
    pub loader: String,
    pub loader_ver: String,
    pub mem: String,
    pub java: String,
    pub jvm: String,
    pub w: String,
    pub h: String,
}

pub fn loader_kind(s: &str) -> LoaderKind {
    match s {
        "fabric" => LoaderKind::Fabric,
        "quilt" => LoaderKind::Quilt,
        "forge" => LoaderKind::Forge,
        "neoforge" => LoaderKind::NeoForge,
        _ => LoaderKind::Vanilla,
    }
}

/// Komut satırı biçimli metni argümanlara böler (tırnaklar korunur)
pub fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut q) = (Vec::new(), String::new(), None::<char>);
    for c in s.chars() {
        match (q, c) {
            (Some(x), c) if c == x => q = None,
            (Some(_), c) => cur.push(c),
            (None, '"' | '\'') => q = Some(c),
            (None, c) if c.is_whitespace() => {
                if !cur.is_empty() {
                    out.push(std::mem::take(&mut cur));
                }
            }
            (None, c) => cur.push(c),
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

pub fn apply_edits(mut i: Instance, e: &Edits) -> Instance {
    if !e.name.trim().is_empty() {
        i.name = e.name.trim().to_string();
    }
    if !e.mc.is_empty() {
        i.mc_version = e.mc.clone();
    }
    i.loader.kind = loader_kind(&e.loader);
    i.loader.version = if i.loader.kind == LoaderKind::Vanilla || e.loader_ver.is_empty() { None } else { Some(e.loader_ver.clone()) };
    i.memory_mb = e.mem.trim().parse::<u32>().ok().filter(|m| *m >= 512);
    i.java_path = Some(e.java.trim().to_string()).filter(|s| !s.is_empty());
    i.extra_jvm_args = split_args(&e.jvm);
    i.resolution = match (e.w.trim().parse::<u32>(), e.h.trim().parse::<u32>()) {
        (Ok(w), Ok(h)) if w >= 200 && h >= 200 => Some((w, h)),
        _ => None,
    };
    i
}

impl Services {
    /// Arka plan iş parçacığında çalıştırır, sonucu arayüz iş parçacığında `done`'a verir
    pub(crate) fn run<T, F, D>(&self, work: F, done: D)
    where
        T: Send + 'static,
        F: FnOnce(&'static AppState) -> T + Send + 'static,
        D: FnOnce(&App, T) + Send + 'static,
    {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            if let Ok(r) = tokio::task::spawn_blocking(move || work(state)).await {
                let _ = ui.upgrade_in_event_loop(move |a| done(&a, r));
            }
        });
    }

    /// Ağ gerektiren (async) çekirdek işi
    pub(crate) fn arun<T, Fut, F, D>(&self, work: F, done: D)
    where
        T: Send + 'static,
        Fut: std::future::Future<Output = T> + Send + 'static,
        F: FnOnce(&'static AppState, west_core::host::AppHandle) -> Fut + Send + 'static,
        D: FnOnce(&App, T) + Send + 'static,
    {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            let r = work(state, app).await;
            let _ = ui.upgrade_in_event_loop(move |a| done(&a, r));
        });
    }

    pub fn detail_load(&self, id: String) {
        self.run(
            {
                let id = id.clone();
                move |state| {
                    let inst = west_core::commands::instance::get_instance(state, id.clone()).ok()?;
                    let (dir, game) = (state.paths.instance_dir(&id), state.paths.instance_game_dir(&id));
                    let files = west_core::content::manage::list(&dir, &game);
                    let worlds = west_core::content::manage::worlds(&game);
                    let backups_root = state.settings.read().backup_dir.clone().map(std::path::PathBuf::from).unwrap_or_else(|| state.paths.backups()).join(&id);
                    let backups = west_core::content::manage::world_backups(&backups_root);
                    let logs = west_core::commands::content::list_logs(state, id.clone());
                    let size = west_core::util::dir_size(&game);
                    let comp = west_core::commands::launch::get_companion(state, id.clone()).ok();
                    let (icon, banner) = (load_img(&inst.icon, 256), load_img(&inst.banner, 1280));
                    Some(Loaded { inst, files, worlds, backups, logs, size, comp, icon, banner })
                }
            },
            move |a, l| match l {
                Some(l) => crate::detail::apply_loaded(a, &id, l),
                None => crate::ui_util::toast(a, "error", &tr("Paket bilgisi okunamadı")),
            },
        );
    }

    /// Mod/kaynak güncellemelerini ağdan denetler
    pub fn detail_check_updates(&self, id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::content::refresh_content(state, id).await }
            },
            move |a, r| crate::detail::on_refreshed(a, &id, r.map_err(|e| e.to_string())),
        );
    }

    pub fn content_set_enabled(&self, id: String, ids: Vec<String>, enabled: bool) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::content::set_content_enabled(state, id, ids, enabled).map_err(|e| e.to_string())
            },
            move |a, r| crate::detail::after_content(a, &id, r, None),
        );
    }

    pub fn content_delete(&self, id: String, ids: Vec<String>) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::content::delete_content(state, id, ids).map_err(|e| e.to_string())
            },
            move |a, r| crate::detail::after_content(a, &id, r, Some(tr("Silindi"))),
        );
    }

    pub fn content_update(&self, id: String, ids: Vec<String>) {
        self.arun(
            {
                let id = id.clone();
                move |state, app| async move { west_core::commands::content::update_content(app, state, id, ids).await.map(|_| ()).map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::after_content(a, &id, r, Some(tr("Güncellendi"))),
        );
    }

    /// Bir içeriğin uyumlu sürümlerini listeler (yükleyici ve Minecraft sürümüne göre süzülür)
    pub fn content_versions(&self, id: String, project: String, file_id: String) {
        let (mc, loader) = crate::detail::current_target();
        self.arun(
            move |state, _| async move { west_core::commands::content::content_versions(state, project).await.map_err(|e| e.to_string()) },
            move |a, r| crate::detail::show_versions(a, &id, &file_id, r, &mc, &loader),
        );
    }

    pub fn content_set_version(&self, id: String, file_id: String, version_id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::content::set_content_version(state, id, file_id, version_id).await.map(|_| ()).map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::after_content(a, &id, r, Some(tr("Sürüm değişti"))),
        );
    }

    pub fn content_add(&self, id: String, paths: Vec<String>) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::content::add_content_files(state, id, paths).map(|v| v.len()).map_err(|e| e.to_string())
            },
            move |a, r| crate::detail::after_content(a, &id, r.map(|_| ()), Some(tr("Dosyalar eklendi"))),
        );
    }

    pub fn datapacks(&self, id: String, world: String) {
        self.arun(
            {
                let (id, world) = (id.clone(), world.clone());
                move |state, _| async move { west_core::commands::content::list_datapacks(state, id, world).await.map_err(|e| e.to_string()) }
            },
            move |a, r: Result<Vec<DataPack>, String>| crate::detail::on_datapacks(a, &id, &world, r),
        );
    }

    pub fn datapack_toggle(&self, id: String, world: String, file: String, enabled: bool) {
        self.arun(
            {
                let (id2, world2) = (id.clone(), world.clone());
                move |state, _| async move { west_core::commands::content::toggle_datapack(state, id2, world2, file, enabled).await.map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::after_datapack(a, &id, &world, r, None),
        );
    }

    pub fn datapack_remove(&self, id: String, world: String, file: String) {
        self.arun(
            {
                let (id2, world2) = (id.clone(), world.clone());
                move |state, _| async move { west_core::commands::content::remove_datapack(state, id2, world2, file).await.map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::after_datapack(a, &id, &world, r, Some(tr("Silindi"))),
        );
    }

    pub fn datapack_add(&self, id: String, world: String, path: String) {
        self.arun(
            {
                let (id2, world2) = (id.clone(), world.clone());
                move |state, _| async move { west_core::commands::content::add_datapack(state, id2, world2, path).await.map(|_| ()).map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::after_datapack(a, &id, &world, r, Some(tr("Veri paketi eklendi."))),
        );
    }

    /// Modrinth'te, paketin Minecraft sürümüne uyan veri paketlerini arar
    pub fn datapack_search(&self, id: String, query: String, done: impl FnOnce(&App, Result<Vec<west_core::content::ContentHit>, String>) + Send + 'static) {
        self.arun(move |state, _| async move { west_core::commands::content::search_datapacks(state, id, query).await.map_err(|e| e.to_string()) }, done);
    }

    pub fn datapack_install(&self, id: String, world: String, project: String, title: String) {
        self.arun(
            {
                let (id2, world2) = (id.clone(), world.clone());
                move |state, _| async move { west_core::commands::content::install_datapack(state, id2, world2, project).await.map(|_| ()).map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::after_datapack(a, &id, &world, r, Some(trf("\"{0}\" kuruldu.", &[&title]))),
        );
    }

    // ───── dünyalar ─────

    pub fn worlds_reload(&self, id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move {
                    let w = west_core::commands::content::list_worlds(state, id.clone()).await.unwrap_or_default();
                    let b = west_core::commands::content::list_world_backups(state, id).await.unwrap_or_default();
                    (w, b)
                }
            },
            move |a, (w, b)| crate::detail::apply_worlds(a, &id, w, b),
        );
    }

    pub fn world_backup(&self, id: String, folder: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::content::backup_world(state, id, folder).await.map_err(|e| e.to_string()) }
            },
            {
                let id2 = id.clone();
                move |a, r| {
                    crate::detail::report(a, r.map(|_| tr("Yedek alındı")));
                    crate::detail::reload_worlds(a, &id2);
                }
            },
        );
    }

    pub fn world_delete(&self, id: String, folder: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::content::delete_world(state, id, folder).map_err(|e| e.to_string())
            },
            move |a, r| {
                crate::detail::report(a, r.map(|_| tr("Dünya Çöp Kutusu'na taşındı")));
                crate::detail::reload_worlds(a, &id);
            },
        );
    }

    pub fn backup_restore(&self, id: String, file: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::content::restore_world_backup(state, id, file).await.map_err(|e| e.to_string()) }
            },
            move |a, r| {
                crate::detail::report(a, r.map(|w| crate::i18n::trf("{0} geri yüklendi", &[&w])));
                crate::detail::reload_worlds(a, &id);
            },
        );
    }

    /// Klasörü (oyun klasörüne göre) ya da yedek klasörünü sistemde açar
    pub fn open_rel(&self, id: String, rel: String) {
        self.run(
            move |state| {
                let p = west_core::commands::content::file_path(state, id, rel)?;
                west_core::commands::files::open_path(state, p, false)
            },
            |a, r| {
                if let Err(e) = r {
                    crate::ui_util::toast(a, "error", &e.to_string());
                }
            },
        );
    }

    pub fn open_backups(&self, id: String) {
        self.run(
            move |state| {
                let p = west_core::commands::content::world_backups_dir(state, id);
                west_core::commands::files::open_path(state, p, false)
            },
            |a, r| {
                if let Err(e) = r {
                    crate::ui_util::toast(a, "error", &e.to_string());
                }
            },
        );
    }

    // ───── loglar ─────

    pub fn logs_reload(&self, id: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::content::list_logs(state, id)
            },
            move |a, l| crate::detail::apply_logs(a, &id, l),
        );
    }

    pub fn log_read(&self, id: String, path: String) {
        self.arun(
            {
                let (id, path) = (id.clone(), path.clone());
                move |state, _| async move { west_core::commands::content::read_log(state, id, path).await.map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail::apply_log_text(a, &id, &path, r),
        );
    }

    pub fn log_share(&self, id: String, path: Option<String>, text: Option<String>) {
        self.arun(
            move |state, _| async move { west_core::commands::content::share_log(state, id, path, text).await.map(|s| s.url).map_err(|e| e.to_string()) },
            crate::detail::after_share,
        );
    }

    pub fn log_pack(&self, id: String) {
        self.arun(
            move |state, app| async move {
                let p = west_core::commands::content::export_debug_pack(state, app, id).await.map_err(|e| e.to_string())?;
                let _ = west_core::commands::files::open_path(state, p.clone(), true);
                Ok::<String, String>(p)
            },
            |a, r| {
                crate::detail::set_log_busy(a, false);
                crate::detail::report(a, r.map(|p| crate::i18n::trf("Hata paketi hazır: {0}", &[&p])));
            },
        );
    }

    // ───── dosyalar ─────

    pub fn files_list(&self, id: String, path: String) {
        crate::detail::want_files(&path);
        self.run(
            {
                let (id, path) = (id.clone(), path.clone());
                move |state| west_core::commands::content::list_files(state, id, path).map_err(|e| e.to_string())
            },
            move |a, r: Result<Vec<FileEntry>, String>| crate::detail::apply_files(a, &id, &path, r),
        );
    }

    pub fn file_open(&self, id: String, rel: String) {
        self.run(
            move |state| {
                let p = west_core::commands::content::file_path(state, id, rel)?;
                west_core::commands::files::open_path(state, p, false)
            },
            |a, r| {
                if let Err(e) = r {
                    crate::ui_util::toast(a, "error", &e.to_string());
                }
            },
        );
    }

    pub fn file_read(&self, id: String, rel: String) {
        crate::detail::want_edit(&rel);
        self.run(
            {
                let (id, rel) = (id.clone(), rel.clone());
                move |state| west_core::commands::files::read_instance_text(state, id, rel).map_err(|e| e.to_string())
            },
            move |a, r| crate::detail::apply_edit(a, &id, &rel, r),
        );
    }

    pub fn file_write(&self, id: String, rel: String, text: String) {
        self.run(
            move |state| west_core::commands::files::write_instance_text(state, id, rel, text).map_err(|e| e.to_string()),
            |a, r| crate::detail::after_save(a, r),
        );
    }

    // ───── ayarlar ─────

    pub fn instance_save(&self, id: String, e: Edits) {
        self.run(
            move |state| {
                let cur = west_core::commands::instance::get_instance(state, id).map_err(|e| e.to_string())?;
                west_core::commands::instance::update_instance(state, apply_edits(cur, &e)).map_err(|e| e.to_string())
            },
            |a, r| crate::detail::after_settings_save(a, r),
        );
    }

    pub fn mc_versions(&self) {
        self.arun(
            |state, _| async move { west_core::commands::versions::list_mc_versions(state, false).await.map_err(|e| e.to_string()) },
            |a, r| crate::detail::show_mc_versions(a, r),
        );
    }

    /// Yükleyici sürümleri; `pick` açıksa seçici açılır, değilse en yeni kararlı sürüm otomatik seçilir
    pub fn loader_versions(&self, kind: String, mc: String, pick: bool) {
        self.arun(
            move |state, _| async move { west_core::commands::versions::list_loader_versions(state, loader_kind(&kind), mc).await.map_err(|e| e.to_string()) },
            move |a, r| crate::detail::show_loader_versions(a, r, pick),
        );
    }

    pub fn java_list(&self) {
        self.arun(
            |state, _| async move { west_core::commands::java::list_java(state).await.map_err(|e| e.to_string()) },
            |a, r| crate::detail::show_java(a, r),
        );
    }

    pub fn companion_set(&self, id: String, cfg: west_core::companion::CompanionConfig) {
        self.run(
            move |state| west_core::commands::launch::set_companion_config(state, id, cfg).map_err(|e| e.to_string()),
            |a, r| {
                if let Err(e) = r {
                    crate::ui_util::toast(a, "error", &e);
                }
            },
        );
    }

    pub fn set_image(&self, id: String, kind: String, path: String) {
        self.run(
            move |state| west_core::commands::instance::set_instance_image(state, id, kind, Some(path)).map(|_| ()).map_err(|e| e.to_string()),
            |a, r| {
                crate::detail::report(a, r.map(|_| tr("Görsel güncellendi")));
                crate::reload(a);
            },
        );
    }

    // ───── paket işlemleri ─────

    pub fn instance_clone(&self, id: String, name: String) {
        self.run(
            move |state| west_core::commands::instance::clone_instance(state, id, name, true).map(|i| i.name).map_err(|e| e.to_string()),
            |a, r| {
                crate::detail::report(a, r.map(|n| crate::i18n::trf("{0} oluşturuldu", &[&n])));
                crate::reload(a);
            },
        );
    }

    pub fn instance_template(&self, id: String, name: String) {
        self.run(
            move |state| west_core::commands::instance::make_template(state, id, name).map(|i| i.name).map_err(|e| e.to_string()),
            |a, r| {
                crate::detail::report(a, r.map(|n| crate::i18n::trf("{0} şablonu oluşturuldu", &[&n])));
                crate::reload(a);
            },
        );
    }

    pub fn instance_rename(&self, id: String, name: String) {
        self.run(
            move |state| {
                let mut i = west_core::commands::instance::get_instance(state, id).map_err(|e| e.to_string())?;
                i.name = name;
                west_core::commands::instance::update_instance(state, i).map(|_| ()).map_err(|e| e.to_string())
            },
            |a, r| {
                crate::detail::report(a, r.map(|_| tr("Yeniden adlandırıldı")));
                crate::reload(a);
            },
        );
    }

    pub fn instance_delete(&self, id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::instance::delete_instance(state, id).await.map_err(|e| e.to_string()) }
            },
            move |a, r| {
                let ok = r.is_ok();
                crate::detail::report(a, r.map(|_| tr("Çöp Kutusu'na taşındı")));
                crate::reload(a);
                if ok {
                    crate::detail::after_delete(a, &id);
                }
            },
        );
    }

    pub fn instance_repair(&self, id: String) {
        self.arun(
            move |state, app| async move { west_core::commands::launch::repair_instance(app, state, id).await.map_err(|e| e.to_string()) },
            |a, r| {
                crate::detail::report(a, r.map(|r| crate::i18n::trf("Onarıldı: {0} oyun dosyası, {1} içerik", &[&r.game_files.to_string(), &r.content.to_string()])));
            },
        );
    }

    pub fn instance_export(&self, id: String, dest: String) {
        self.arun(
            move |state, _| async move {
                west_core::commands::content::export_mrpack(state, id, dest, "1.0.0".into(), vec![]).await.map(|r| r.path).map_err(|e| e.to_string())
            },
            |a, r| crate::detail::report(a, r.map(|p| crate::i18n::trf("Dışa aktarıldı: {0}", &[&p]))),
        );
    }

    pub fn instance_shortcut(&self, id: String) {
        self.run(
            move |state| west_core::commands::invite::create_shortcut(state, id, None).map_err(|e| e.to_string()),
            |a, r| crate::detail::report(a, r.map(|p| crate::i18n::trf("Kısayol oluşturuldu: {0}", &[&p]))),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jvm_args_split() {
        assert_eq!(split_args("-Xmx2G  -Dfoo=\"a b\" -XX:+UseG1GC"), vec!["-Xmx2G", "-Dfoo=a b", "-XX:+UseG1GC"]);
        assert!(split_args("   ").is_empty());
    }

    #[test]
    fn edits_are_applied() {
        let json = r#"{"id":"x","name":"Eski","icon":null,"group":null,"mcVersion":"1.20.1","loader":{"kind":"vanilla","version":null},"versionId":null,"javaPath":null,"memoryMb":null,"resolution":null,"created":"2026-01-01T00:00:00Z","lastPlayed":null,"importedFrom":null}"#;
        let i: Instance = serde_json::from_str(json).unwrap();
        let e = Edits { name: " Yeni ".into(), mc: "1.21.1".into(), loader: "fabric".into(), loader_ver: "0.16.9".into(), mem: "4096".into(), java: "".into(), jvm: "-Xss1M".into(), w: "1280".into(), h: "720".into() };
        let o = apply_edits(i, &e);
        assert_eq!((o.name.as_str(), o.mc_version.as_str()), ("Yeni", "1.21.1"));
        assert_eq!(o.loader.kind, LoaderKind::Fabric);
        assert_eq!(o.loader.version.as_deref(), Some("0.16.9"));
        assert_eq!((o.memory_mb, o.resolution, o.java_path), (Some(4096), Some((1280, 720)), None));
        assert_eq!(o.extra_jvm_args, vec!["-Xss1M"]);
    }
}
