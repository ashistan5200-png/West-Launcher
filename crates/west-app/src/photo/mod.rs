//! WestPhoto: resim düzenleyici (Paket E).

pub mod doc;
pub mod fx;
pub mod history;
pub mod select;
pub mod text;
pub mod tools;

use crate::{App, Services};

pub fn wire(_app: &App, _svc: Option<Services>) {}
pub fn demo(_app: &App) {}
pub fn shot(_app: &App, _overlay: &str) {}

/// Dosyayı düzenleyicide aç
pub fn open(_app: &App, _path: &str) {}
/// WestPhoto açıkken tuş; true = tüketildi
pub fn key(_app: &App, _text: &str, _ctrl: bool, _shift: bool) -> bool {
    false
}

#[cfg(test)]
mod perf {
    use super::doc::*;
    use std::sync::Arc;

    /// `cargo test --release -p west-app photo::perf -- --ignored`
    #[test]
    #[ignore]
    fn composite_4k_under_300ms() {
        let (w, h) = (4000u32, 2250u32);
        let mut d = Doc::from_pixmap(blank(w, h), "bg");
        for i in 0..3 {
            d.new_layer("k");
            let l = d.layers.last_mut().unwrap();
            for (j, px) in Arc::make_mut(&mut l.pix).data_mut().chunks_exact_mut(4).enumerate() {
                px.copy_from_slice(&[(j % 251) as u8 / 2, 40, 90, 128]);
            }
            l.opacity = 0.8;
            l.blend = if i == 1 { Blend::Multiply } else { Blend::Normal };
        }
        let t = std::time::Instant::now();
        let p = d.flatten();
        let ms = t.elapsed().as_millis();
        eprintln!("4000x2250, 4 katman: {ms} ms");
        assert!(p.data()[3] > 0);
        assert!(ms < 300, "{ms} ms");
    }
}
