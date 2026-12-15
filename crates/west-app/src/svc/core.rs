//! Services (core)

use crate::i18n::{tr, trf};
use super::Services;
use crate::App;
use slint::Weak;

impl Services {
    /// Çalışan oyunu durdurur (yalnızca "Durdur" eylemi buraya gelir)
    pub fn stop(&self, id: String) {
        let _ = west_core::commands::launch::kill_instance(self.state, id);
    }

    /// Oyna/Durdur düğmesi: çalışıyorsa durdurur, değilse başlatır
    pub fn play_or_stop(&self, id: String) {
        if crate::host::is_running(&id) {
            self.stop(id);
        } else {
            self.launch(id, None);
        }
    }

    /// Paketi (isteğe bağlı sunucuya katılarak) başlatır. Zaten çalışıyorsa ya da başlatılıyorsa dokunmaz, bildirim gösterir.
    pub fn launch(&self, id: String, join: Option<String>) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        if crate::ashi::hunt::hunting(&id) {
            let _ = ui.upgrade_in_event_loop(|a| crate::ui_util::toast(&a, "info", &tr("Ashi suçlu avında; bitince oynayabilirsin")));
            return;
        }
        if crate::host::is_running(&id) || !crate::host::begin_launch(&id) {
            let _ = ui.upgrade_in_event_loop(|a| crate::ui_util::toast(&a, "info", &tr("Oyun zaten çalışıyor")));
            return;
        }
        let name = crate::prefs::get::<String>("offline.name").filter(|n| !n.trim().is_empty()).unwrap_or_else(|| std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| tr("Oyuncu")));
        let name: String = name.chars().take(16).collect();
        let _ = ui.upgrade_in_event_loop(|a| {
            a.set_busy(true);
            a.set_progress(0.0);
            a.set_status(tr("Başlatılıyor…").into());
        });
        self.rt.spawn(async move {
            let rid = id.clone();
            let res = west_core::commands::launch::launch_instance(app, state, id, None, Some(name), join).await;
            crate::host::end_launch(&rid);
            let _ = ui.upgrade_in_event_loop(move |a| match res {
                Ok(_) => {
                    crate::reload(&a);
                    a.set_busy(false);
                    a.set_status(tr("Oyun çalışıyor").into());
                }
                Err(e) => {
                    a.set_busy(false);
                    a.set_status(trf("Hata: {0}", &[&e]).into());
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
                    Some(i) => trf("Yeni sürüm var: {0} ({1}). İndirme sayfası: {2}", &[&i.version, &i.title, &i.page_url]),
                    None => trf("Güncelsin (sürüm {0}).", &[&s.current]),
                },
                Err(e) => e.to_string(),
            };
            let _ = ui.upgrade_in_event_loop(move |a| a.set_status(msg.into()));
        });
    }

    pub fn settings(&self) -> west_core::settings::Settings {
        west_core::commands::settings::get_settings(self.state)
    }

    /// Bellekteki ayar hemen güncellenir (ardışık okumalar tutarlı kalsın); disk yazımı ve Discord ayarı sıralı bir arka plan iş parçacığında yapılır
    pub fn save_settings(&self, s: west_core::settings::Settings) {
        use std::sync::{mpsc, OnceLock};
        static SAVER: OnceLock<mpsc::Sender<west_core::settings::Settings>> = OnceLock::new();
        let state = self.state;
        crate::i18n::apply_lang(&s.language);
        *state.settings.write() = s.clone();
        let tx = SAVER.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<west_core::settings::Settings>();
            std::thread::spawn(move || {
                while let Ok(mut s) = rx.recv() {
                    // aradaki eski kayıtları atla: yalnızca en sonuncusu yazılır
                    while let Ok(next) = rx.try_recv() {
                        s = next;
                    }
                    if let Err(e) = west_core::commands::settings::save_settings(state, s) {
                        tracing::warn!("ayarlar kaydedilemedi: {e}");
                    }
                }
            });
            tx
        });
        let _ = tx.send(s);
    }
}
