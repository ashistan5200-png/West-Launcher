//! Services (photo): görüntü okuma/çözme, kaydetme, dışa aktarma ve panoya kopyalama. Ağır işler iş parçacığında yapılır.

use super::Services;
use crate::photo::doc::Doc;
use crate::App;
use slint::{ComponentHandle, Weak};
use std::path::PathBuf;
use west_core::commands::screenshots as sc;

/// Çözülmüş görüntü: genişlik, yükseklik, düz RGBA
pub type Decoded = (u32, u32, Vec<u8>);

impl Services {
    pub fn photo_load(&self, path: String, ui: Weak<App>) {
        let state = self.state;
        std::thread::spawn(move || {
            let res: Result<Decoded, String> = sc::read_screenshot(state, path.clone()).map_err(|e| e.to_string()).and_then(|bytes| {
                image::load_from_memory(&bytes).map(|i| {
                    let rgba = i.to_rgba8();
                    (rgba.width(), rgba.height(), rgba.into_raw())
                }).map_err(|e| e.to_string())
            });
            let _ = ui.upgrade_in_event_loop(move |a| crate::photo::loaded(&a, &path, res));
        });
    }

    /// Düzenlenmiş görüntüyü kopya olarak kaydeder (orijinal korunur)
    pub fn photo_save(&self, source: String, doc: Doc, close: bool, ui: Weak<App>) {
        let (state, me) = (self.state, self.clone());
        std::thread::spawn(move || {
            let res = crate::photo::encode(&doc, false).and_then(|png| {
                use base64::Engine;
                let b64 = base64::engine::general_purpose::STANDARD.encode(png);
                sc::save_screenshot_edit(state, source, b64).map_err(|e| e.to_string())
            });
            let _ = ui.upgrade_in_event_loop(move |a| {
                if let Ok(s) = &res {
                    me.gallery_thumbs(vec![s.path.clone()]);
                    crate::gallery::refresh(a.as_weak());
                }
                crate::photo::saved(&a, res.map(|s| s.file), close);
            });
        });
    }

    pub fn photo_export(&self, dest: PathBuf, doc: Doc, ui: Weak<App>) {
        std::thread::spawn(move || {
            let jpg = matches!(dest.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(), Some("jpg" | "jpeg"));
            let res = crate::photo::encode(&doc, jpg).and_then(|bytes| {
                use base64::Engine;
                sc::export_png(dest.display().to_string(), base64::engine::general_purpose::STANDARD.encode(bytes)).map_err(|e| e.to_string())
            });
            let _ = ui.upgrade_in_event_loop(move |a| crate::photo::exported(&a, res));
        });
    }

    pub fn photo_copy(&self, doc: Doc, ui: Weak<App>) {
        let app = self.app.clone();
        std::thread::spawn(move || {
            let res = crate::photo::encode(&doc, false).and_then(|png| {
                use base64::Engine;
                sc::copy_png_bytes(app, base64::engine::general_purpose::STANDARD.encode(png)).map_err(|e| e.to_string())
            });
            let _ = ui.upgrade_in_event_loop(move |a| crate::photo::copied(&a, res));
        });
    }
}
