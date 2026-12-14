//! Masaüstü bildirimleri (Ayarlar → Genel → Masaüstü bildirimleri ile kapatılabilir)

use crate::state::AppState;
use crate::host::{AppHandle, Emitter, Manager};

/// Bildirim gönder. `only_when_away`: launcher penceresi öndeyse gösterme (kullanıcı zaten görüyor).
pub fn send(app: &AppHandle, title: &str, body: &str, only_when_away: bool) {
    if !app.state::<AppState>().settings.read().notifications {
        return;
    }
    if only_when_away {
        if app.0.window_focused() {
            return;
        }
    }
    app.0.notify(title, body);
}
