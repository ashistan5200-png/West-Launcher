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

impl Services {
    /// Minecraft sürümleri (en yeni başta, 120 tane): (kimlik, tam sürüm mü)
    pub fn news_versions(&self, done: impl FnOnce(&crate::App, Vec<(String, bool)>) + Send + 'static) {
        self.arun(
            |state, _| async move {
                west_core::commands::versions::list_mc_versions(state, true).await.map(|v| v.into_iter().take(120).map(|e| (e.id, e.kind == "release")).collect()).unwrap_or_default()
            },
            done,
        );
    }

    pub fn news_diff(&self, version: String, base: Option<String>, done: impl FnOnce(&crate::App, Result<west_core::news::AssetDiff, String>) + Send + 'static) {
        self.arun(move |state, _| async move { west_core::commands::news::news_asset_diff(state, version, base).await.map_err(|e| e.to_string()) }, done);
    }

    /// Doku küçük resimlerini 16'şar 16'şar çözüp verir; `put` false dönerse (eski istek) durur
    pub fn news_thumbs(&self, version: String, paths: Vec<String>, put: impl Fn(&crate::App, usize, Vec<Option<image::RgbaImage>>) -> bool + Send + Sync + 'static) {
        let (state, ui) = (self.state, self.ui.clone());
        let put = std::sync::Arc::new(put);
        std::thread::spawn(move || {
            for (n, chunk) in paths.chunks(16).enumerate() {
                let imgs: Vec<Option<image::RgbaImage>> = chunk
                    .iter()
                    .map(|p| {
                        let bytes = west_core::commands::news::news_texture(state, version.clone(), p.clone()).ok()?;
                        let img = image::load_from_memory(&bytes).ok()?.to_rgba8();
                        // animasyon şeritleri uzun olur: ilk kareyi al
                        let side = img.width().max(1);
                        let img = if img.height() > side { image::imageops::crop_imm(&img, 0, 0, side, side).to_image() } else { img };
                        Some(image::imageops::resize(&img, 80, 80, image::imageops::FilterType::Nearest))
                    })
                    .collect();
                let put = put.clone();
                let go = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(true));
                let go2 = go.clone();
                let _ = ui.upgrade_in_event_loop(move |a| {
                    if !put(&a, n * 16, imgs) {
                        go2.store(false, std::sync::atomic::Ordering::SeqCst);
                    }
                });
                std::thread::sleep(std::time::Duration::from_millis(30));
                if !go.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }
            }
        });
    }

    pub fn news_export(&self, dest: String, version: Option<String>, path: Option<String>, hash: Option<String>) {
        self.arun(
            move |state, _| async move { west_core::commands::news::news_export(state, dest, version, path, hash).await.map_err(|e| e.to_string()) },
            |a, r| match r {
                Ok(()) => crate::ui_util::toast(a, "ok", &crate::i18n::tr("Kaydedildi")),
                Err(e) => crate::ui_util::toast(a, "error", &e),
            },
        );
    }
}
