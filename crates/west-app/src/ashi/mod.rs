//! Ashi: maskot, çökme çözücü, suçlu avı, rehber balonları (Paket D doldurur).

use crate::{App, Services};

pub fn wire(_app: &App, _svc: Option<Services>) {}
pub fn demo(_app: &App) {}
pub fn shot(_app: &App, _overlay: &str) {}

pub fn on_game_exit(_app: &App, _payload: serde_json::Value) {}
/// `ashi` olayları (avın ilerlemesi)
pub fn on_event(_app: &App, _payload: serde_json::Value) {}
/// Ashi'nin ruh hali ("sit-wave", "happy", …)
pub fn set_mood(_app: &App, _mood: &str) {}
/// Rehber balonu dizisi: (başlık, metin)
pub fn guide(_app: &App, _steps: Vec<(String, String)>) {}
