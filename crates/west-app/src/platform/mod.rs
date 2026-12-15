//! İşletim sistemine özgü işler: bağlantı açma, dosya gösterme, `westclient://` kaydı, bildirim kimliği.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(windows)]
mod windows;

/// Uygulama kimliği (klasik sürümle aynı: bildirimler tek grupta toplanır)
pub const APP_ID: &str = "dev.west.launcher";

/// Dış bağlantı aç: yalnızca https; `westclient://` işletim sistemine gitmeden uygulama içinde işlenir
pub fn open_url(u: &str) {
    if u.starts_with("westclient://") {
        crate::deeplink::open_internal(u);
        return;
    }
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

/// Klasörü dosya yöneticisinde aç
pub fn open_path(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

/// Dosyayı dosya yöneticisinde seçili göster (Linux'ta klasörünü açar)
pub fn reveal(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(format!("/select,{}", p.display())).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg("-R").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    open_path(p.parent().unwrap_or(p));
}

/// Geliştirme derlemesinden (`target/debug|release`) çalışıyorsa kayıt yapılmaz
pub fn is_dev_build(exe: &std::path::Path) -> bool {
    let c: Vec<String> = exe.components().map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    c.iter().enumerate().any(|(i, s)| {
        s == "target" && c.get(i + 1).is_some_and(|n| n == "debug" || n == "release" || c.get(i + 2).is_some_and(|m| m == "debug" || m == "release"))
    })
}

/// `westclient://` bağlantı türünü işletim sistemine kaydeder (yinelenebilir; yalnızca kurulu konumdan çalışırken)
pub fn register_scheme() {
    let Ok(exe) = std::env::current_exe() else { return };
    if is_dev_build(&exe) {
        return;
    }
    #[cfg(windows)]
    windows::register_scheme(&exe);
    #[cfg(target_os = "linux")]
    linux::register_scheme(&exe);
    #[cfg(not(any(windows, target_os = "linux")))]
    let _ = exe;
}

/// İşletim sistemi açılışında erken çalışan hazırlık: macOS'ta bağlantı olay işleyicisi (olay döngüsünden önce)
pub fn early_init() {
    #[cfg(target_os = "macos")]
    macos::install_url_handler();
}

/// Bildirimlerin klasik sürümle aynı kimlikle gelmesi için
pub fn init_notifications() {
    #[cfg(target_os = "macos")]
    let _ = notify_rust::set_application(APP_ID);
    #[cfg(windows)]
    windows::set_app_id();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn dev_build_detection() {
        assert!(is_dev_build(Path::new("/home/u/west/target/debug/west-client")));
        assert!(is_dev_build(Path::new("/home/u/west/target/release/west-client")));
        assert!(is_dev_build(Path::new("/home/u/west/target/x86_64-pc-windows-msvc/release/west-client.exe")));
        assert!(!is_dev_build(Path::new("/usr/bin/west-client")));
        assert!(!is_dev_build(Path::new("/tmp/.mount_West/usr/bin/west-client")));
    }
}
