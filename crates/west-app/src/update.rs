//! Uygulama içi güncelleme (Paket B doldurur).

use crate::{App, Services};

pub fn wire(_app: &App, _svc: Option<Services>) {}
pub fn demo(_app: &App) {}
pub fn shot(_app: &App, _overlay: &str) {}

/// `update-status` olayı
pub fn on_status(_app: &App, _payload: serde_json::Value) {}

/// Güncelleme penceresini açar (Ayarlar > Hakkında "Denetle")
pub fn open(_app: &App) {}
