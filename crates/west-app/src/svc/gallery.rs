//! Services (gallery): ekran görüntüsü işleri. Disk ve ağ işleri arayüz iş parçacığının dışında yapılır; sonuç `gallery::done_*` ile döner.

use super::Services;
use std::path::PathBuf;
use west_core::commands::screenshots as sc;

impl Services {
    /// Eksik küçük resimleri üretir; her biri hazır oldukça `screenshot-thumb` olayı gelir
    pub fn gallery_thumbs(&self, paths: Vec<String>) {
        if !paths.is_empty() {
            sc::generate_thumbs(self.app.clone(), paths);
        }
    }

    pub fn gallery_copy(&self, path: String) {
        let (app, state, ui) = (self.app.clone(), self.state, self.ui.clone());
        self.rt.spawn_blocking(move || {
            let r = sc::copy_screenshot(app, state, path).map_err(|e| e.to_string());
            let _ = ui.upgrade_in_event_loop(move |a| crate::gallery::done_copy(&a, r));
        });
    }

    /// Bağlantıyla paylaş (West hesabı gerekir); bağlantı panoya konur
    pub fn gallery_share(&self, path: String) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn(async move {
            let r = sc::share_screenshot(state, path.clone()).await.map_err(|e| e.to_string());
            let link = r.as_ref().ok().cloned();
            if let Some(l) = link {
                let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(l));
            }
            let _ = ui.upgrade_in_event_loop(move |a| crate::gallery::done_share(&a, &path, r));
        });
    }

    /// `dest` bir dosya (tek görüntü) ya da klasör (çoklu) olabilir
    pub fn gallery_export(&self, paths: Vec<String>, dest: PathBuf) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn_blocking(move || {
            let mut done = 0usize;
            let mut err = None;
            let multi = paths.len() > 1 || dest.is_dir();
            for p in &paths {
                let target = if multi {
                    let name = std::path::Path::new(p).file_name().map(|n| n.to_os_string()).unwrap_or_default();
                    let mut t = dest.join(&name);
                    let mut n = 2;
                    while t.exists() {
                        let stem = std::path::Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        let ext = std::path::Path::new(&name).extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                        t = dest.join(format!("{stem} ({n}).{ext}"));
                        n += 1;
                    }
                    t
                } else {
                    dest.clone()
                };
                match sc::export_screenshot(state, p.clone(), target.display().to_string()) {
                    Ok(()) => done += 1,
                    Err(e) => err = Some(e.to_string()),
                }
            }
            let _ = ui.upgrade_in_event_loop(move |a| crate::gallery::done_export(&a, done, err));
        });
    }

    /// Çöp kutusuna taşır; başarılı olanların yolları geri döner
    pub fn gallery_delete(&self, paths: Vec<String>) {
        let (state, ui) = (self.state, self.ui.clone());
        self.rt.spawn_blocking(move || {
            let mut ok = Vec::new();
            let mut err = None;
            for p in paths {
                match sc::delete_screenshot(state, p.clone()) {
                    Ok(()) => ok.push(p),
                    Err(e) => err = Some(e.to_string()),
                }
            }
            let _ = ui.upgrade_in_event_loop(move |a| crate::gallery::done_delete(&a, ok, err));
        });
    }

    pub fn gallery_folder(&self, instance_id: &str) -> PathBuf {
        PathBuf::from(sc::screenshots_folder(self.state, instance_id.to_string()))
    }
}
