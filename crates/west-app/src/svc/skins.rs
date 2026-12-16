//! Services (skins)

use crate::i18n::{tr, trf};
use super::Services;
use crate::App;
use slint::{ComponentHandle, Weak};

impl Services {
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

    pub fn delete_skin(&self, id: String) -> Result<(), String> {
        west_core::commands::skins::delete_skin(self.state, id).map_err(|e| e.to_string())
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
                None => tr("Skin uygulamak için etkin bir hesap gerekir."),
                Some(v) => match west_core::commands::accounts::apply_skin(state, skin_id, v.uuid).await {
                    Ok(_) => trf("{0} hesabına uygulandı.", &[&v.username]),
                    Err(e) => e.to_string(),
                },
            };
            let _ = ui.upgrade_in_event_loop(move |a| a.set_skin_apply_msg(msg.into()));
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
