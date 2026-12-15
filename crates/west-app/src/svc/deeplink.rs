//! Services (deeplink): davet bilgisi, davetten kurulum ve bekleyen bağlantılar.

use super::Services;

impl Services {
    /// Davetin özetini alır; sonuç arayüz iş parçacığında `deeplink::show_info`'ya gider
    pub fn invite_info(&self, code: String) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let res = west_core::commands::invite::invite_info(state, code).await.map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a| crate::deeplink::show_info(&a, res));
        });
    }

    /// Davetteki paketi kurar (kuruluysa onu alır), sonra sunucuya katılarak başlatır
    pub fn invite_install(&self, code: String, server: Option<String>) {
        let (state, ui, me) = (self.state, self.ui.clone(), self.clone());
        self.rt.spawn(async move {
            match west_core::commands::invite::invite_install(state, code).await {
                Ok(inst) => {
                    let id = inst.id.clone();
                    let _ = ui.upgrade_in_event_loop(move |a| {
                        crate::reload(&a);
                        crate::deeplink::close(&a);
                        me.launch(id, server);
                    });
                }
                Err(e) => {
                    let msg = e.to_string();
                    let _ = ui.upgrade_in_event_loop(move |a| crate::deeplink::show_info(&a, Err(msg)));
                }
            }
        });
    }

    /// Arayüz hazır olmadan gelen davet ve oyna bağlantıları (bir kez alınır)
    pub fn take_pending(&self) -> (Option<String>, Option<west_core::shortcut::PlayLink>) {
        (west_core::commands::invite::take_pending_invite(self.state), west_core::commands::invite::take_pending_play(self.state))
    }
}
