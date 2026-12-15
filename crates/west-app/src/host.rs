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
                let _ = self.ui.upgrade_in_event_loop(|app| {
                    app.set_busy(false);
                    app.set_status("".into());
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
                        let addr = rows[i].address.clone();
                        let res = west_core::features::probe(&addr).await;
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
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        let name = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "Oyuncu".into());
        let name: String = name.chars().take(16).collect();
        let _ = ui.upgrade_in_event_loop(|a| {
            a.set_busy(true);
            a.set_progress(0.0);
            a.set_status("Başlatılıyor…".into());
        });
        self.rt.spawn(async move {
            let res = west_core::commands::launch::launch_instance(app, state, id, None, Some(name), None).await;
            let _ = ui.upgrade_in_event_loop(move |a| match res {
                Ok(_) => {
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
