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

    /// Sunucu ve haber listelerini arka planda yükle
    pub fn load_remote(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        let ui2 = ui.clone();
        self.rt.spawn(async move {
            let list = west_core::features::server_list(&state.http).await;
            let items: Vec<crate::ServerItem> = list
                .into_iter()
                .filter(|s| s.java != Some(false))
                .map(|s| crate::ServerItem { name: s.name.into(), address: s.address.into(), desc: s.desc.into(), tags: s.tags.join(" · ").into() })
                .collect();
            let _ = ui.upgrade_in_event_loop(move |a| a.set_servers(slint::ModelRc::new(slint::VecModel::from(items))));
        });
        self.rt.spawn(async move {
            if let Ok(notes) = west_core::news::patch_notes(&state.http, &state.paths, 20).await {
                let items: Vec<crate::NewsItem> = notes
                    .into_iter()
                    .map(|n| crate::NewsItem { title: n.title.into(), version: n.version.into(), date: n.date.chars().take(10).collect::<String>().into(), kind: n.kind.into(), summary: n.summary.into() })
                    .collect();
                let _ = ui2.upgrade_in_event_loop(move |a| a.set_news(slint::ModelRc::new(slint::VecModel::from(items))));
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
