//! Ortak arayüz hizmetleri: onay penceresi, bildirim şeridi, dosya/klasör seçiciler, resim dönüştürme.

use crate::{App, ConfirmState, Toast, ToastState};
use slint::{ComponentHandle, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;

type ConfirmCb = Box<dyn FnOnce(bool)>;

thread_local! {
    static PENDING: RefCell<Option<ConfirmCb>> = const { RefCell::new(None) };
    static NEXT_ID: Cell<i32> = const { Cell::new(1) };
}

/// `main::setup` çağırır: onay yanıtını bekleyen işleyiciye iletir, bildirim kapatmayı bağlar
pub fn wire(app: &App) {
    app.global::<ConfirmState>().on_answered(|yes| {
        if let Some(cb) = PENDING.with(|p| p.borrow_mut().take()) {
            cb(yes);
        }
    });
    let weak = app.as_weak();
    app.global::<ToastState>().on_dismissed(move |id| {
        if let Some(a) = weak.upgrade() {
            remove_toast(&a, id);
        }
    });
}

/// Onay penceresi aç; yanıt (evet = true) `done`'a gelir. Zaten açık bir onay varsa o iptal sayılır.
pub fn confirm(app: &App, title: &str, body: &str, label: &str, danger: bool, done: impl FnOnce(bool) + 'static) {
    if let Some(old) = PENDING.with(|p| p.borrow_mut().replace(Box::new(done))) {
        old(false);
    }
    let s = app.global::<ConfirmState>();
    s.set_title(title.into());
    s.set_body(body.into());
    s.set_confirm_label(label.into());
    s.set_danger(danger);
    s.set_open(true);
}

fn remove_toast(app: &App, id: i32) {
    let s = app.global::<ToastState>();
    let items: Vec<Toast> = s.get_items().iter().filter(|t| t.id != id).collect();
    s.set_items(ModelRc::new(VecModel::from(items)));
}

/// Köşede kısa bildirim: kind = "ok" | "error" | "info"; 4 sn sonra kendiliğinden kapanır
pub fn toast(app: &App, kind: &str, text: &str) {
    let id = NEXT_ID.with(|n| {
        let v = n.get();
        n.set(v + 1);
        v
    });
    let s = app.global::<ToastState>();
    let mut items: Vec<Toast> = s.get_items().iter().collect();
    items.push(Toast { id, kind: kind.into(), text: text.into() });
    if items.len() > 4 {
        items.remove(0);
    }
    s.set_items(ModelRc::new(VecModel::from(items)));
    let weak = app.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
        if let Some(a) = weak.upgrade() {
            remove_toast(&a, id);
        }
    });
}

/// Seçici penceresini ayrı iş parçacığında açar; sonuç arayüz iş parçacığında `done`'a verilir
fn dialog(f: impl FnOnce() -> Option<PathBuf> + Send + 'static, done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    std::thread::spawn(move || {
        let r = f();
        let _ = slint::invoke_from_event_loop(move || done(r));
    });
}

pub fn pick_file(filter_name: &str, exts: &[&str], done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    let (n, e): (String, Vec<String>) = (filter_name.to_string(), exts.iter().map(|s| s.to_string()).collect());
    dialog(move || rfd::FileDialog::new().add_filter(n, &e).pick_file(), done);
}

pub fn pick_folder(done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    dialog(|| rfd::FileDialog::new().pick_folder(), done);
}

pub fn save_file(default_name: &str, filter_name: &str, exts: &[&str], done: impl FnOnce(Option<PathBuf>) + Send + 'static) {
    let (d, n, e): (String, String, Vec<String>) = (default_name.to_string(), filter_name.to_string(), exts.iter().map(|s| s.to_string()).collect());
    dialog(move || rfd::FileDialog::new().set_file_name(d).add_filter(n, &e).save_file(), done);
}

/// RGBA resmi Slint resmine çevirir (küçük/orta boyutlar için; büyük listeler iş parçacığında çözülüp ham veriyle gelmeli)
pub fn to_image(img: &image::RgbaImage) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(img.as_raw(), img.width(), img.height()))
}
