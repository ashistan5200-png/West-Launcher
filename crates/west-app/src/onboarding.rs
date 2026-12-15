//! Kurulum sihirbazı ve tanıtım turu (Paket K doldurur).

use crate::{App, Services};

pub fn wire(_app: &App, _svc: Option<Services>) {}
pub fn demo(_app: &App) {}
pub fn shot(_app: &App, _overlay: &str) {}

/// Tanıtım turunu başlatır
pub fn start_tour(_app: &App) {}

/// Kurulum sihirbazını yeniden açar (Paket K doldurur)
pub fn start_wizard(_app: &App) {}
