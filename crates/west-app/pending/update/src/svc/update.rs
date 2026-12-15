//! Services (update): güncelleme penceresinin işleri. Ağ işleri tokio'da, sonuç arayüze `upgrade_in_event_loop` ile döner.

use super::Services;
use crate::UpdateState;
use slint::ComponentHandle;

impl Services {
    /// Yeni sürüm denetler. Sonuç `update-status` olayıyla gelir (`update::on_status`); hata olursa pencerede gösterilir.
    pub fn update_check(&self) {
        let (app, ui) = (self.app.clone(), self.ui.clone());
        let _ = ui.upgrade_in_event_loop(|a| {
            let st = a.global::<UpdateState>();
            st.set_checking(true);
            st.set_error("".into());
        });
        self.rt.spawn(async move {
            let res = west_core::commands::updater::check_update(app).await;
            let _ = ui.upgrade_in_event_loop(move |a| match res {
                Ok(_) => a.global::<UpdateState>().set_checking(false), // asıl durum olayla geldi
                Err(e) => crate::update::check_failed(&a, &e.to_string()),
            });
        });
    }

    /// Yeni sürümü indirir (kurmaz). Gerekir: west-core `commands::updater::download_update` (bkz. diffs.md).
    pub fn update_download(&self) {
        let (app, ui) = (self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            if let Err(e) = west_core::commands::updater::download_update(app).await {
                let _ = ui.upgrade_in_event_loop(move |a| crate::update::check_failed(&a, &e.to_string()));
            }
        });
    }

    /// İndirir (gerekirse), kurulumu başlatır ve uygulamayı kapatır. Oyun açıkken çekirdek reddeder; mesaj pencerede görünür.
    pub fn update_install(&self) {
        let (app, ui) = (self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            if let Err(e) = west_core::commands::updater::install_update(app).await {
                let _ = ui.upgrade_in_event_loop(move |a| crate::update::check_failed(&a, &e.to_string()));
            }
        });
    }
}
