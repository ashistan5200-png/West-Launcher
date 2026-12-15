//! Windows: `westclient://` kaydı (HKCU) ve bildirim kimliği. Bu ortamda derlenip denenmedi.

use std::path::Path;
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

const CLASS: &str = r"Software\Classes\westclient";

pub fn register_scheme(exe: &Path) {
    let cmd = format!("\"{}\" \"%1\"", exe.display());
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    // Zaten bu exe'yi gösteriyorsa dokunma
    if hkcu.open_subkey(format!(r"{CLASS}\shell\open\command")).and_then(|k| k.get_value::<String, _>("")).map(|v| v == cmd).unwrap_or(false) {
        return;
    }
    let res = (|| -> std::io::Result<()> {
        let (k, _) = hkcu.create_subkey(CLASS)?;
        k.set_value("", &"URL:West Client")?;
        k.set_value("URL Protocol", &"")?;
        let (c, _) = hkcu.create_subkey(format!(r"{CLASS}\shell\open\command"))?;
        c.set_value("", &cmd)?;
        Ok(())
    })();
    match res {
        Ok(()) => tracing::info!("westclient:// bağlantısı kaydedildi"),
        Err(e) => tracing::warn!("westclient:// kaydı yazılamadı: {e}"),
    }
}

/// Toast bildirimleri klasik sürümle aynı kimlikle gruplansın
pub fn set_app_id() {
    #[link(name = "shell32")]
    extern "system" {
        fn SetCurrentProcessExplicitAppUserModelID(id: *const u16) -> i32;
    }
    let w: Vec<u16> = super::APP_ID.encode_utf16().chain(Some(0)).collect();
    unsafe {
        SetCurrentProcessExplicitAppUserModelID(w.as_ptr());
    }
    let _ = notify_rust::set_application(super::APP_ID);
}
