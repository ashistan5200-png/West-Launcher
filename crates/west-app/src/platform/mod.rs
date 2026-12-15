//! İşletim sistemine özgü işler (Paket A: windows/macos/linux alt modülleri ve bağlantı kaydı).

/// Dış bağlantı aç (yalnızca https)
pub fn open_url(u: &str) {
    if !u.starts_with("https://") {
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(u).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(u).spawn();
}
