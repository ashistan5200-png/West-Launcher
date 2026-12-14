//! Çekirdeğin arayüzle konuştuğu tek nokta: olay gönderme, durum erişimi ve arka plan işi başlatma.
//! Arayüz (Slint uygulaması) bir `Host` uygular; çekirdek hiçbir arayüz kitaplığını bilmez.

use crate::state::AppState;
use serde::Serialize;
use std::future::Future;
use std::sync::{Arc, OnceLock};

/// Arayüzün uyguladığı sözleşme
pub trait Host: Send + Sync + 'static {
    /// Arayüze bir olay gönder (ör. "progress", "game-log")
    fn emit_json(&self, event: &str, payload: serde_json::Value);
    /// Uygulama durumu
    fn app_state(&self) -> &AppState;
    /// Ana pencere öndeyse true (bildirimler için)
    fn window_focused(&self) -> bool {
        false
    }
    /// Ana pencereyi yönet
    fn window(&self, _cmd: WindowCmd) {}
    /// Gömülü kaynakların (companion jar'ları vb.) klasörü
    fn resource_dir(&self) -> std::path::PathBuf {
        std::path::PathBuf::new()
    }
    /// PNG baytlarını panoya koy
    fn copy_png(&self, _png: &[u8]) -> Result<(), String> {
        Err("pano desteklenmiyor".into())
    }
    /// Masaüstü bildirimi göster
    fn notify(&self, _title: &str, _body: &str) {}
    /// Uygulamadan çık
    fn exit(&self, _code: i32) {}
}

/// Ana pencereye gönderilen komutlar
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCmd {
    Minimize,
    Hide,
    Show,
    Focus,
}

/// Çekirdek kodunun elinde taşıdığı tutamaç (eskiden Tauri'nin AppHandle'ı)
#[derive(Clone)]
pub struct AppHandle(pub Arc<dyn Host>);

/// `app.emit(...)` çağrılarının yerine geçen özellik; yalnızca eski kodun `use` satırları için
pub trait Emitter {}
/// `app.state::<AppState>()` çağrıları için; yalnızca eski kodun `use` satırları için
pub trait Manager {}

impl AppHandle {
    pub fn new(host: Arc<dyn Host>) -> Self {
        Self(host)
    }
    pub fn emit<S: Serialize>(&self, event: &str, payload: S) -> Result<(), String> {
        let v = serde_json::to_value(payload).map_err(|e| e.to_string())?;
        self.0.emit_json(event, v);
        Ok(())
    }
    pub fn app_version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }
    /// `app.state::<AppState>()` ile aynı kullanım
    pub fn state<T>(&self) -> &AppState {
        self.0.app_state()
    }
}

static RT: OnceLock<tokio::runtime::Handle> = OnceLock::new();

/// Uygulama başında bir kez: arka plan işlerinin çalışacağı tokio çalışma zamanı
pub fn set_runtime(h: tokio::runtime::Handle) {
    let _ = RT.set(h);
}

/// Arka planda bir iş başlat
pub fn spawn<F>(fut: F) -> tokio::task::JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    match tokio::runtime::Handle::try_current() {
        Ok(h) => h.spawn(fut),
        Err(_) => RT.get().expect("tokio çalışma zamanı ayarlanmamış").spawn(fut),
    }
}
