//! `westclient://` davetleri ve oyna bağlantıları (Paket A doldurur).

use crate::{App, Services};

pub fn wire(_app: &App, _svc: Option<Services>) {}
pub fn demo(_app: &App) {}
pub fn shot(_app: &App, _overlay: &str) {}

/// `west-invite` ve `west-play` olayları
pub fn on_event(_app: &App, _event: &str, _payload: serde_json::Value) {}
