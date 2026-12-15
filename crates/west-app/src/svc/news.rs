//! Services (news)

use super::Services;

impl Services {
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
}
