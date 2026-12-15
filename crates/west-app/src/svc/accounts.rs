//! Services (accounts)

use crate::i18n::tr;
use super::Services;

impl Services {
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
                        a.set_acc_msg(tr("Kodu girince bu pencereyi açık bırak; giriş otomatik tamamlanır.").into());
                    });
                }
                Err(e) => {
                    let m = e.to_string();
                    let _ = ui.upgrade_in_event_loop(move |a| a.set_acc_msg(m.into()));
                }
            }
        });
    }
}
