//! Services (ashi): çökme çözümleme, onarım, mod kapatma, suçlu avı ve maskot skini.

use super::Services;
use crate::App;
use west_core::commands::ashi as core;

fn offline_name() -> String {
    let name = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "Oyuncu".into());
    name.chars().take(16).collect()
}

impl Services {
    fn instance_name(&self, id: &str) -> String {
        west_core::commands::instance::list_instances(self.state)
            .ok()
            .and_then(|l| l.into_iter().find(|i| i.id == id).map(|i| i.name))
            .unwrap_or_else(|| id.to_string())
    }

    /// Son çökmeyi çözümler; `auto` = oyun çökünce kendiliğinden (işe yaramazsa suçlu avı önerilir)
    pub fn analyze_crash(&self, id: String, mod_count: usize, auto: bool) {
        let (state, ui) = (self.state, self.ui.clone());
        let name = self.instance_name(&id);
        self.rt.spawn(async move {
            let res = core::analyze_crash(state, id.clone(), None).await.map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ashi::solver::on_analysis(&a, id, name, mod_count, auto, res));
        });
    }

    pub fn fix_mod(&self, id: String, file: String, location: Option<String>) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let res = core::fix_mod(state, id, file, location).await.map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ashi::solver::on_fixed(&a, res));
        });
    }

    pub fn undo_fix(&self, id: String, fixed: String, backup: String) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let res = core::undo_fix(state, id, fixed, backup).map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ashi::solver::on_undone(&a, res));
        });
    }

    /// Modları `.jar.disabled` yapar; `from_hunt` = av sonucu kartından
    pub fn disable_mods(&self, id: String, files: Vec<String>, from_hunt: bool) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let res = core::disable_mods(state, id, files).map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a: App| {
                if from_hunt {
                    crate::ashi::hunt::on_disabled(&a, res);
                } else {
                    crate::ashi::solver::on_disabled(&a, res);
                }
            });
        });
    }

    /// Av planı (mod sayısı, en çok tur) → onay penceresi
    pub fn plan_hunt(&self, id: String, name: String, _mod_count: usize) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let res = core::plan_hunt(state, id.clone()).map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ashi::hunt::on_plan(&a, id, name, res));
        });
    }

    /// Avı başlatır (çevrimdışı ad ve hesap, `launch` gibi çözülür); ilerleme `ashi` olaylarıyla gelir
    pub fn start_hunt(&self, id: String) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        self.rt.spawn(async move {
            let res = core::start_hunt(app, state, id.clone(), None, Some(offline_name())).await.map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ashi::hunt::on_started(&a, id, res));
        });
    }

    pub fn cancel_hunt(&self, id: String) {
        let (state, app, ui) = (self.state, self.app.clone(), self.ui.clone());
        let res = core::cancel_hunt(app, state, id);
        if let Err(e) = res {
            let msg = e.to_string();
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ui_util::toast(&a, "error", &msg));
        }
    }

    /// Ashi'nin skini (24 saat önbellekli); hata olursa paketli skin kalır
    pub fn load_ashi_skin(&self) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let Ok(skin) = core::ashi_skin(state).await else { return };
            let b64 = skin.data_url.split_once(',').map(|x| x.1).unwrap_or("").to_string();
            use base64::Engine;
            let Ok(png) = base64::engine::general_purpose::STANDARD.decode(b64) else { return };
            let slim = skin.slim;
            let _ = ui.upgrade_in_event_loop(move |a: App| crate::ashi::apply_skin(&a, &png, slim));
        });
    }
}
