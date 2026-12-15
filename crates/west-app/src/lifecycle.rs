//! Başlangıç ve kapanış işleri (Paket A doldurur): günlük, göç, güncelleme denetimi, dil, başlangıç sayfası.

use crate::host::Services;

/// Komut satırından gelen başlatma seçenekleri
#[derive(Default, Clone)]
pub struct LaunchArgs {
    pub minimized: bool,
    /// `westclient://` bağlantıları
    pub urls: Vec<String>,
}

/// `App::new`'den önce çağrılır
pub fn init_logging() {}

/// Arayüz kurulduktan sonra bir kez çağrılır
pub fn startup(_svc: &Services, _args: &LaunchArgs) {}
