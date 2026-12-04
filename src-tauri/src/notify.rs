//! Masaüstü bildirimleri (Ayarlar → Genel → Masaüstü bildirimleri ile kapatılabilir)

use crate::state::AppState;
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

/// Bildirim gönder. `only_when_away`: launcher penceresi öndeyse gösterme (kullanıcı zaten görüyor).
pub fn send(app: &AppHandle, title: &str, body: &str, only_when_away: bool) {
    if !app.state::<AppState>().settings.read().notifications {
        return;
    }
    if only_when_away {
        let focused = app.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
        if focused {
            return;
        }
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        tracing::warn!("bildirim gösterilemedi: {e}");
    }
}
