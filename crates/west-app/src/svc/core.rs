//! Services (core)

use super::Services;
use crate::App;
use slint::Weak;

impl Services {
    /// Paketi (isteğe bağlı sunucuya katılarak) başlatır; zaten çalışıyorsa durdurur
    pub fn launch(&self, id: String, join: Option<String>) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        if crate::host::RUNNING.lock().unwrap().contains(&id) {
            let _ = west_core::commands::launch::kill_instance(state, id);
            return;
        }
        let name = crate::prefs::get::<String>("offline.name").filter(|n| !n.trim().is_empty()).unwrap_or_else(|| std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "Oyuncu".into()));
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
                crate::host::RUNNING.lock().unwrap().push(rid);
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

    /// "Oyna": hesap yoksa offline adla oyunu başlat; ilerleme ve hata arayüzde görünür
    pub fn play(&self, id: String) {
        self.launch(id, None);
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
}
