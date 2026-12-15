//! Çekirdeğin (west-core) arayüzle konuştuğu yer: olaylar Slint penceresine, işler tokio'ya gider.

use crate::App;
use slint::{ComponentHandle, Weak};
use std::sync::Arc;
use west_core::host::{AppHandle, Host, WindowCmd};
use west_core::paths::Paths;
use west_core::state::AppState;

struct SlintHost {
    state: &'static AppState,
    ui: Weak<App>,
}

impl Host for SlintHost {
    fn emit_json(&self, event: &str, payload: serde_json::Value) {
        match event {
            "progress" => {
                let cur = payload["current"].as_u64().unwrap_or(0) as f32;
                let tot = payload["total"].as_u64().unwrap_or(0).max(1) as f32;
                let stage = payload["stage"].as_str().unwrap_or("").to_string();
                let msg = payload["message"].as_str().map(str::to_string);
                let done = stage == "done";
                let _ = self.ui.upgrade_in_event_loop(move |app| {
                    app.set_busy(!done);
                    app.set_progress(if done { 1.0 } else { cur / tot });
                    app.set_status(if done { "Hazır".into() } else { msg.unwrap_or_else(|| stage_label(&stage)).into() });
                });
            }
            "game-exit" => {
                if let Some(id) = payload["instanceId"].as_str() {
                    RUNNING.lock().unwrap().retain(|r| r != id);
                }
                let _ = self.ui.upgrade_in_event_loop(|app| {
                    app.set_busy(false);
                    app.set_status("".into());
                    crate::reload(&app);
                    crate::home::load(app.as_weak());
                });
            }
            "ms-login" => {
                let status = payload["status"].as_str().unwrap_or("").to_string();
                let user = payload["username"].as_str().unwrap_or("").to_string();
                let msg = payload["message"].as_str().unwrap_or("").to_string();
                let _ = self.ui.upgrade_in_event_loop(move |app| {
                    app.set_acc_code("".into());
                    app.set_acc_msg(match status.as_str() {
                        "done" => format!("{user} olarak giriş yapıldı."),
                        "error" => msg,
                        _ => String::new(),
                    }.into());
                    crate::accounts::push(&app);
                });
            }
            _ => {}
        }
    }
    fn app_state(&self) -> &AppState {
        self.state
    }
    fn window(&self, cmd: WindowCmd) {
        let _ = self.ui.upgrade_in_event_loop(move |app| {
            let w = app.window();
            match cmd {
                WindowCmd::Minimize => w.set_minimized(true),
                WindowCmd::Hide => w.hide().unwrap_or(()),
                WindowCmd::Show => {
                    let _ = w.show();
                    w.set_minimized(false);
                }
                WindowCmd::Focus => {}
            }
        });
    }
    fn copy_png(&self, png: &[u8]) -> Result<(), String> {
        let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
        let data = arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: std::borrow::Cow::Owned(img.into_raw()) };
        arboard::Clipboard::new().and_then(|mut c| c.set_image(data)).map_err(|e| e.to_string())
    }
    fn notify(&self, title: &str, body: &str) {
        let (t, b) = (title.to_string(), body.to_string());
        std::thread::spawn(move || {
            let _ = notify_rust::Notification::new().summary(&t).body(&b).show();
        });
    }
    fn resource_dir(&self) -> std::path::PathBuf {
        std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).unwrap_or_default()
    }
    fn exit(&self, _code: i32) {
        let _ = slint::quit_event_loop();
    }
}

fn stage_label(stage: &str) -> String {
    match stage {
        "manifest" => "Sürüm bilgisi alınıyor…",
        "libraries" => "Kütüphaneler indiriliyor…",
        "assets" => "Oyun dosyaları indiriliyor…",
        "natives" => "Yerel dosyalar çıkarılıyor…",
        "java" => "Java hazırlanıyor…",
        "loader" => "Mod yükleyici kuruluyor…",
        _ => "Hazırlanıyor…",
    }
    .to_string()
}

/// Çalışan oyunların paket kimlikleri
pub static RUNNING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

pub fn running_ids() -> Vec<String> {
    RUNNING.lock().unwrap().clone()
}

#[derive(Clone)]
pub struct Services {
    state: &'static AppState,
    app: AppHandle,
    rt: tokio::runtime::Handle,
    ui: Weak<App>,
}

impl Services {
    pub fn start(ui: Weak<App>, rt: tokio::runtime::Handle) -> Self {
        let paths = Paths::new(Paths::default_root());
        let _ = paths.ensure();
        let state: &'static AppState = Box::leak(Box::new(AppState::new(paths)));
        let app = AppHandle::new(Arc::new(SlintHost { state, ui: ui.clone() }));
        Self { state, app, rt, ui }
    }

    /// Keşfet araması: sonuçlar gelince arayüze yazılır; eski istekler yok sayılır
    pub fn browse(&self, q: west_core::content::SearchQuery) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static GEN: AtomicU64 = AtomicU64::new(0);
        let my = GEN.fetch_add(1, Ordering::SeqCst) + 1;
        let (state, ui) = (self.state, self.ui.clone());
        let _ = ui.upgrade_in_event_loop(|a| a.set_br_loading(true));
        self.rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            if GEN.load(Ordering::SeqCst) != my {
                return;
            }
            let r = west_core::commands::content::search_content(state, q).await;
            if GEN.load(Ordering::SeqCst) != my {
                return;
            }
            let _ = ui.upgrade_in_event_loop(move |a| match r {
                Ok(res) => crate::browse::show(&a, &res.hits, res.total, None),
                Err(e) => crate::browse::show(&a, &[], 0, Some(e.to_string())),
            });
        });
    }

    pub fn add_offline(&self, name: String) -> Result<(), String> {
        west_core::commands::accounts::add_offline_account(self.state, name).map(|_| ()).map_err(|e| e.to_string())
    }
    pub fn set_active(&self, uuid: String) {
        let _ = west_core::commands::accounts::set_active_account(self.state, uuid);
    }
    pub fn remove_account(&self, uuid: String) {
        let _ = west_core::commands::accounts::remove_account(self.state, uuid);
    }
    pub fn ms_login(&self) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            match west_core::commands::accounts::ms_login_start(app, state).await {
                Ok(c) => {
                    let _ = ui.upgrade_in_event_loop(move |a| {
                        a.set_acc_code(c.user_code.into());
                        a.set_acc_url(c.verification_uri.into());
                        a.set_acc_msg("Kodu girince bu pencereyi açık bırak; giriş otomatik tamamlanır.".into());
                    });
                }
                Err(e) => {
                    let m = e.to_string();
                    let _ = ui.upgrade_in_event_loop(move |a| a.set_acc_msg(m.into()));
                }
            }
        });
    }

    pub fn latest_release(&self, ui: Weak<App>) {
        let state = self.state;
        self.rt.spawn(async move {
            if let Ok(v) = west_core::commands::versions::list_mc_versions(state, false).await {
                if let Some(first) = v.first().map(|m| m.id.clone()) {
                    let _ = ui.upgrade_in_event_loop(move |a| {
                        if a.get_new_version().is_empty() {
                            a.set_new_version(first.into());
                        }
                    });
                }
            }
        });
    }

    pub fn create_instance(&self, ui: Weak<App>, name: String, mc: String, loader: String) {
        use west_core::instance::{Loader, LoaderKind, NewInstance};
        let state = self.state;
        self.rt.spawn(async move {
            let res: Result<(), String> = async {
                let kind = match loader.as_str() {
                    "fabric" => LoaderKind::Fabric,
                    "quilt" => LoaderKind::Quilt,
                    "forge" => LoaderKind::Forge,
                    "neoforge" => LoaderKind::NeoForge,
                    _ => LoaderKind::Vanilla,
                };
                let mc = if mc.is_empty() {
                    west_core::commands::versions::list_mc_versions(state, false).await.map_err(|e| e.to_string())?.first().map(|m| m.id.clone()).ok_or("Sürüm listesi boş")?
                } else {
                    mc
                };
                let version = if kind == LoaderKind::Vanilla {
                    None
                } else {
                    let v = west_core::commands::versions::list_loader_versions(state, kind, mc.clone()).await.map_err(|e| e.to_string())?;
                    let pick = v.iter().find(|x| x.stable).or_else(|| v.first()).map(|x| x.version.clone());
                    Some(pick.ok_or_else(|| format!("{mc} için bu yükleyici sürümü yok"))?)
                };
                west_core::commands::instance::create_instance(state, NewInstance { name, mc_version: mc, loader: Loader { kind, version }, icon: None, group: None })
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
            .await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                a.set_modal_busy(false);
                match res {
                    Ok(()) => {
                        if a.get_modal() == 1 {
                            a.set_modal(0);
                        }
                        a.set_new_name("".into());
                        crate::reload(&a);
                    }
                    Err(e) => a.set_modal_msg(e.into()),
                }
            });
        });
    }

    pub fn trash_load(&self, ui: Weak<App>) {
        let state = self.state;
        self.rt.spawn(async move {
            let items = west_core::commands::instance::list_trash(state).await.unwrap_or_default();
            let rows = crate::modals::trash_rows(items);
            let _ = ui.upgrade_in_event_loop(move |a| crate::modals::set_rows(&a, rows));
        });
    }

    pub fn trash_restore(&self, ui: Weak<App>, key: String) {
        let state = self.state;
        self.rt.spawn(async move {
            let r = west_core::commands::instance::restore_trash(state, key).await;
            let items = west_core::commands::instance::list_trash(state).await.unwrap_or_default();
            let rows = crate::modals::trash_rows(items);
            let _ = ui.upgrade_in_event_loop(move |a| {
                crate::modals::set_rows(&a, rows);
                a.set_modal_msg(match r { Ok(i) => format!("{} geri yüklendi.", i.name), Err(e) => e.to_string() }.into());
                crate::reload(&a);
            });
        });
    }

    pub fn trash_purge(&self, ui: Weak<App>, key: Option<String>) {
        let state = self.state;
        self.rt.spawn(async move {
            let _ = west_core::commands::instance::purge_trash(state, key).await;
            let items = west_core::commands::instance::list_trash(state).await.unwrap_or_default();
            let rows = crate::modals::trash_rows(items);
            let _ = ui.upgrade_in_event_loop(move |a| crate::modals::set_rows(&a, rows));
        });
    }

    pub fn detect(&self, ui: Weak<App>) {
        self.rt.spawn(async move {
            let list = west_core::commands::importer::detect_launchers().await;
            let rows = crate::modals::found_rows(list);
            let _ = ui.upgrade_in_event_loop(move |a| crate::modals::set_rows(&a, rows));
        });
    }

    pub fn import(&self, ui: Weak<App>, found: west_core::importer::Found) {
        let (state, app) = (self.state, self.app.clone());
        self.rt.spawn(async move {
            let r = west_core::commands::importer::import_instance(app, state, found, None, true).await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                a.set_modal_msg(match r { Ok(i) => format!("{} aktarıldı.", i.name), Err(e) => e.to_string() }.into());
                crate::reload(&a);
            });
        });
    }

    pub fn import_modpack(&self, ui: Weak<App>, path: String) {
        let (state, app) = (self.state, self.app.clone());
        self.rt.spawn(async move {
            let r = west_core::commands::content::import_modpack_file(app, state, path).await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                a.set_modal_msg(match r { Ok(i) => format!("{} kuruldu.", i.name), Err(e) => e.to_string() }.into());
                crate::reload(&a);
            });
        });
    }

    pub fn load_skins(&self, ui: Weak<App>) {
        let state = self.state;
        std::thread::spawn(move || {
            let list: Vec<crate::skins::Skin> = west_core::commands::skins::list_skins(state)
                .into_iter()
                .filter_map(|s| {
                    Some(crate::skins::Skin { id: s.entry.id, name: s.entry.name, slim: s.entry.slim, favorite: s.entry.favorite, used: s.entry.last_used.is_some(), png: crate::skins::decode(&s.data_url)? })
                })
                .collect();
            let _ = ui.upgrade_in_event_loop(move |a| {
                *crate::skins::SKINS.lock().unwrap() = list;
                crate::skins::push(&a);
            });
        });
    }

    pub fn update_skin(&self, id: String, slim: Option<bool>, favorite: Option<bool>) {
        let _ = west_core::commands::skins::update_skin(self.state, id, None, slim, favorite);
    }

    pub fn delete_skin(&self, id: String) {
        let _ = west_core::commands::skins::delete_skin(self.state, id);
    }

    pub fn import_skin(&self, ui: Weak<App>, path: String) {
        let state = self.state;
        let me = self.clone();
        std::thread::spawn(move || {
            if west_core::commands::skins::import_skin_file(state, path).is_ok() {
                me.load_skins(ui);
            }
        });
    }

    pub fn apply_skin(&self, ui: Weak<App>, skin_id: String) {
        let state = self.state;
        self.rt.spawn(async move {
            let store = west_core::accounts::AccountStore::load(&state.paths.accounts_file());
            let acc = store.views().into_iter().find(|v| v.active);
            let msg = match acc {
                None => "Skin uygulamak için etkin bir hesap gerekir.".to_string(),
                Some(v) => match west_core::commands::accounts::apply_skin(state, skin_id, v.uuid).await {
                    Ok(_) => format!("{} hesabına uygulandı.", v.username),
                    Err(e) => e.to_string(),
                },
            };
            let _ = ui.upgrade_in_event_loop(move |a| a.set_skin_apply_msg(msg.into()));
        });
    }

    /// Sunucuya en son oynanan pakette katıl
    pub fn join_server(&self, addr: String) {
        let paths = &self.state.paths;
        let mut list = west_core::instance::InstanceManager::new(paths).list().unwrap_or_default();
        list.retain(|i| !i.is_template);
        list.sort_by(|a, b| b.last_played.cmp(&a.last_played));
        match list.first() {
            Some(i) => self.launch(i.id.clone(), Some(addr)),
            None => {
                let _ = self.ui.upgrade_in_event_loop(|a| a.set_status("Önce bir instance oluştur.".into()));
            }
        }
    }

    pub fn check_update(&self, ui: Weak<App>) {
        let app = self.app.clone();
        self.rt.spawn(async move {
            let msg = match west_core::commands::updater::check_update(app).await {
                Ok(s) => match s.info {
                    Some(i) => format!("Yeni sürüm var: {} ({}). İndirme sayfası: {}", i.version, i.title, i.page_url),
                    None => format!("Güncelsin (sürüm {}).", s.current),
                },
                Err(e) => e.to_string(),
            };
            let _ = ui.upgrade_in_event_loop(move |a| a.set_status(msg.into()));
        });
    }

    pub fn settings(&self) -> west_core::settings::Settings {
        west_core::commands::settings::get_settings(self.state)
    }

    pub fn save_settings(&self, s: west_core::settings::Settings) {
        let _ = west_core::commands::settings::save_settings(self.state, s);
    }

    /// Sunucu listesini yükle, her sunucuyu (en fazla 4 eşzamanlı) yokla; haberleri getir
    pub fn load_remote(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        self.spawn_servers();
        let ui2 = ui.clone();
        self.rt.spawn(async move {
            if let Ok(notes) = west_core::news::patch_notes(&state.http, &state.paths, 40).await {
                *crate::news::NOTES.lock().unwrap() = notes
                    .into_iter()
                    .map(|n| crate::news::Note { title: n.title, version: n.version, date: n.date, release: n.kind == "release", summary: n.summary })
                    .collect();
                let _ = ui2.upgrade_in_event_loop(|a| crate::news::push(&a));
            }
        });
        self.rt.spawn(async move {
            if let Ok(list) = west_core::news::mod_updates(&state.http, 40).await {
                let items = crate::news::mod_items(list);
                let _ = ui.upgrade_in_event_loop(move |a| a.set_mods(slint::ModelRc::new(slint::VecModel::from(items))));
            }
        });
    }

    pub fn spawn_servers(&self) {
        static SRV_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let my = SRV_GEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let list = west_core::features::server_list(&state.http).await;
            let rows: Vec<crate::servers::Row> = list
                .into_iter()
                .filter(|s| s.java != Some(false))
                .map(|s| crate::servers::Row { name: s.name, address: s.address, desc: s.desc, region: s.region, tags: s.tags.join(" "), ..Default::default() })
                .collect();
            *crate::servers::ROWS.lock().unwrap() = rows.clone();
            let u = ui.clone();
            let _ = u.upgrade_in_event_loop(|a| crate::servers::push(&a));
            let next = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let rows = std::sync::Arc::new(rows);
            let mut workers = Vec::new();
            for _ in 0..4 {
                let (next, rows, ui) = (next.clone(), rows.clone(), ui.clone());
                workers.push(tokio::spawn(async move {
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= rows.len() {
                            break;
                        }
                        if SRV_GEN.load(std::sync::atomic::Ordering::SeqCst) != my {
                            break;
                        }
                        let addr = rows[i].address.clone();
                        let res = west_core::features::probe(&addr).await;
                        if SRV_GEN.load(std::sync::atomic::Ordering::SeqCst) != my {
                            break;
                        }
                        {
                            let mut g = crate::servers::ROWS.lock().unwrap();
                            if let Some(r) = g.iter_mut().find(|r| r.address == addr) {
                                match &res {
                                    Ok(p) => {
                                        r.state = 1;
                                        r.online = p.online;
                                        r.max = p.max;
                                        r.ping = p.ping_ms;
                                        r.version = p.mc_version.clone().unwrap_or_else(|| p.version_name.clone());
                                        r.motd = p.motd.clone();
                                    }
                                    Err(_) => r.state = 2,
                                }
                            }
                        }
                        let _ = ui.upgrade_in_event_loop(|a| crate::servers::push(&a));
                    }
                }));
            }
            for w in workers {
                let _ = w.await;
            }
        });
    }

    /// "Oyna": hesap yoksa offline adla oyunu başlat; ilerleme ve hata arayüzde görünür
    pub fn play(&self, id: String) {
        self.launch(id, None);
    }

    /// Paketi (isteğe bağlı sunucuya katılarak) başlatır; zaten çalışıyorsa durdurur
    pub fn launch(&self, id: String, join: Option<String>) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        if RUNNING.lock().unwrap().contains(&id) {
            let _ = west_core::commands::launch::kill_instance(state, id);
            return;
        }
        let name = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "Oyuncu".into());
        let name: String = name.chars().take(16).collect();
        let _ = ui.upgrade_in_event_loop(|a| {
            a.set_busy(true);
            a.set_progress(0.0);
            a.set_status("Başlatılıyor…".into());
        });
        self.rt.spawn(async move {
            let rid = id.clone();
            let res = west_core::commands::launch::launch_instance(app, state, id, None, Some(name), join).await;
            if res.is_ok() {
                RUNNING.lock().unwrap().push(rid);
            }
            let _ = ui.upgrade_in_event_loop(move |a| match res {
                Ok(_) => {
                    crate::reload(&a);
                    a.set_busy(false);
                    a.set_status("Oyun çalışıyor".into());
                }
                Err(e) => {
                    a.set_busy(false);
                    a.set_status(format!("Hata: {e}").into());
                }
            });
        });
    }
}
