//! Services (skinedit): editörde çizilen skini arşive kaydet, oyuncu skinini al

use super::Services;
use crate::App;
use slint::{ComponentHandle, Weak};

impl Services {
    pub fn save_edited_skin(&self, ui: Weak<App>, png: Vec<u8>, name: String, slim: bool) {
        let (state, me) = (self.state, self.clone());
        std::thread::spawn(move || {
            use base64::Engine;
            let b64 = base64::engine::general_purpose::STANDARD.encode(&png);
            let res = west_core::commands::skins::save_skin_png(state, b64, name, slim).map(|s| s.entry.id).map_err(|e| e.to_string());
            let ui2 = ui.clone();
            let _ = ui.upgrade_in_event_loop(move |a| {
                let ok = res.is_ok();
                crate::skinedit::on_saved(&a, res);
                if ok {
                    me.load_skins(ui2);
                }
            });
        });
    }

    pub fn import_player_skin(&self, ui: Weak<App>, name: String) {
        let (state, me) = (self.state, self.clone());
        self.rt.spawn(async move {
            let res = west_core::commands::skins::import_skin_player(state, name.clone()).await;
            let _ = ui.upgrade_in_event_loop(move |a| match res {
                Ok(s) => {
                    a.set_skin_selected(s.entry.id.into());
                    me.load_skins(a.as_weak());
                    crate::ui_util::toast(&a, "ok", &crate::i18n::trf("{0} skini arşive eklendi", &[&name]));
                }
                Err(e) => crate::ui_util::toast(&a, "error", &e.to_string()),
            });
        });
    }
}
