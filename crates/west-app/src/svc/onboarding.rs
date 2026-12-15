//! Services (onboarding): kurulum sihirbazının tarama, aktarım ve kayıt işleri.

use super::Services;
use west_core::importer::Found;

impl Services {
    /// Bilgisayardaki diğer launcher'ları tarar; sonuç arayüz iş parçacığında `onboarding::got_found`'a gelir
    pub fn wizard_detect(&self) {
        let ui = self.ui.clone();
        self.rt.spawn(async move {
            let list = west_core::commands::importer::detect_launchers().await;
            let _ = ui.upgrade_in_event_loop(move |a| crate::onboarding::got_found(&a, list));
        });
    }

    /// Seçili paketleri sırayla aktarır; ilerleme bildirimle, sonda kütüphane yenilenir
    pub fn wizard_import(&self, list: Vec<Found>) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            let (mut ok, mut failed) = (0usize, 0usize);
            for f in list {
                match west_core::commands::importer::import_instance(app.clone(), state, f, None, true).await {
                    Ok(_) => ok += 1,
                    Err(e) => {
                        failed += 1;
                        tracing::warn!("aktarım başarısız: {e}");
                    }
                }
            }
            let _ = ui.upgrade_in_event_loop(move |a| {
                crate::reload(&a);
                if ok > 0 {
                    crate::ui_util::toast(&a, "ok", &crate::i18n::trf("{0} paket aktarıldı", &[&ok]));
                }
                if failed > 0 {
                    crate::ui_util::toast(&a, "error", &crate::i18n::trf("{0} paket aktarılamadı", &[&failed]));
                }
            });
        });
    }

    /// Sihirbaz bitti: bir daha açılışta gösterilmesin
    pub fn onboarding_done(&self) {
        let mut s = self.settings();
        s.onboarding_done = true;
        self.save_settings(s);
    }

    /// Sihirbazda seçilen dil
    pub fn set_language(&self, lang: &str) {
        let mut s = self.settings();
        s.language = lang.to_string();
        self.save_settings(s);
    }
}
