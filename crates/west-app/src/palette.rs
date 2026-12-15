//! Komut paleti ve genel kısayollar (Paket K doldurur).
//! Tuş yönlendirme sırası: palet açıksa palet → WestPhoto açıksa `photo::key` → ışık kutusu açıksa `gallery::key`
//! → skin editörü açıksa `skinedit::key` → genel kısayollar (Ctrl+K, Ctrl+N, Ctrl+, F5).

use crate::{App, LightboxState, PaletteState, PhotoState, Services, SkinEditState};
use slint::ComponentHandle;

pub fn wire(app: &App, _svc: Option<Services>) {
    let weak = app.as_weak();
    app.global::<PaletteState>().on_key(move |text, ctrl, shift| {
        let Some(a) = weak.upgrade() else { return false };
        key(&a, text.as_str(), ctrl, shift)
    });
}

pub fn demo(_app: &App) {}
pub fn shot(_app: &App, _overlay: &str) {}

/// Kök tuş işleyicisi; true = tuş tüketildi
pub fn key(app: &App, text: &str, ctrl: bool, shift: bool) -> bool {
    if app.global::<PaletteState>().get_open() {
        return palette_key(app, text, ctrl, shift);
    }
    if app.global::<PhotoState>().get_open() {
        return crate::photo::key(app, text, ctrl, shift);
    }
    if app.global::<LightboxState>().get_open() {
        return crate::gallery::key(app, text, ctrl, shift);
    }
    if app.global::<SkinEditState>().get_open() {
        return crate::skinedit::key(app, text, ctrl, shift);
    }
    global_key(app, text, ctrl, shift)
}

fn palette_key(_app: &App, _text: &str, _ctrl: bool, _shift: bool) -> bool {
    false
}

fn global_key(_app: &App, _text: &str, _ctrl: bool, _shift: bool) -> bool {
    false
}
