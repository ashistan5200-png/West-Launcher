//! Masaüstü kısayolu: tıklanınca westclient://oyna/<id> açılır, launcher paketi başlatır.

use crate::error::{AppError, Result};
use crate::instance::Instance;
use std::path::PathBuf;

pub fn play_url(id: &str) -> String {
    format!("westclient://oyna/{id}")
}

/// westclient://oyna/<id> → id
pub fn id_from_url(url: &str) -> Option<String> {
    let rest = url.strip_prefix("westclient://")?.trim_end_matches('/');
    let id = rest.strip_prefix("oyna/")?;
    let ok = !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| id.to_string())
}

fn desktop() -> Result<PathBuf> {
    let d = dirs::desktop_dir().or_else(|| dirs::home_dir().map(|h| h.join("Desktop"))).ok_or_else(|| AppError::msg(crate::i18n::t("Masaüstü klasörü bulunamadı")))?;
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// Kısayolu masaüstüne yazar, dosya yolunu döndürür.
pub fn create(inst: &Instance) -> Result<PathBuf> {
    let name = crate::paths::folder_name(&inst.name);
    let url = play_url(&inst.id);
    let dir = desktop()?;
    #[cfg(windows)]
    let (file, body) = {
        let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        (dir.join(format!("{name}.url")), format!("[InternetShortcut]\r\nURL={url}\r\nIconFile={exe}\r\nIconIndex=0\r\n"))
    };
    #[cfg(target_os = "macos")]
    let (file, body) = (
        dir.join(format!("{name}.webloc")),
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict><key>URL</key><string>{url}</string></dict></plist>\n"),
    );
    #[cfg(not(any(windows, target_os = "macos")))]
    let (file, body) = {
        let icon = inst.icon.clone().filter(|p| std::path::Path::new(p).is_file()).unwrap_or_else(|| "west-launcher".into());
        (
            dir.join(format!("{name}.desktop")),
            format!("[Desktop Entry]\nType=Application\nName={}\nComment=West Client\nExec=xdg-open {url}\nIcon={icon}\nTerminal=false\nCategories=Game;\n", inst.name.replace('\n', " ")),
        )
    };
    std::fs::write(&file, body)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755));
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_play_links() {
        assert_eq!(id_from_url("westclient://oyna/hayatta-kalma").as_deref(), Some("hayatta-kalma"));
        assert_eq!(id_from_url("westclient://oyna/abc/").as_deref(), Some("abc"));
        assert_eq!(id_from_url("westclient://oyna/../x"), None);
        assert_eq!(id_from_url("westclient://katil/AB12CD34"), None);
    }
}
