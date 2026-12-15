//! Linux: AppImage için `westclient://` kaydı (deb kendi .desktop dosyasını getirir).

use std::path::Path;

const FILE: &str = "west-client-url.desktop";

/// `.desktop` içeriği; `exec` AppImage yoludur
pub fn desktop_entry(exec: &str) -> String {
    format!(
        "[Desktop Entry]\nType=Application\nName=West Client\nExec=\"{}\" %u\nMimeType=x-scheme-handler/westclient;\nNoDisplay=true\nTerminal=false\n",
        exec.replace('\\', "\\\\").replace('"', "\\\"")
    )
}

pub fn register_scheme(_exe: &Path) {
    let Some(appimage) = std::env::var_os("APPIMAGE") else { return };
    let Some(home) = std::env::var_os("XDG_DATA_HOME").map(std::path::PathBuf::from).or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".local/share"))) else { return };
    let dir = home.join("applications");
    let path = dir.join(FILE);
    let body = desktop_entry(&appimage.to_string_lossy());
    // Aynı içerik zaten yazılıysa bir şey yapma
    if std::fs::read_to_string(&path).map(|c| c == body).unwrap_or(false) {
        return;
    }
    if std::fs::create_dir_all(&dir).is_err() || std::fs::write(&path, body).is_err() {
        return;
    }
    let _ = std::process::Command::new("xdg-mime").args(["default", FILE, "x-scheme-handler/westclient"]).status();
    tracing::info!("westclient:// bağlantısı AppImage'a kaydedildi");
}

#[cfg(test)]
mod tests {
    #[test]
    fn entry() {
        let e = super::desktop_entry("/opt/West Client.AppImage");
        assert!(e.contains("Exec=\"/opt/West Client.AppImage\" %u"));
        assert!(e.contains("MimeType=x-scheme-handler/westclient;"));
    }
}
