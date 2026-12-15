//! WestPhoto: resim düzenleyici (Paket E doldurur).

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
