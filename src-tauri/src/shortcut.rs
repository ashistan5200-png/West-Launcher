//! Masaüstü kısayolu: tıklanınca westclient://oyna/<id> açılır, launcher paketi başlatır.

use crate::error::{AppError, Result};
use crate::instance::Instance;
use std::path::PathBuf;

/// Kısayolun açacağı paket ve isteğe bağlı hedef: "world:<klasör>" ya da sunucu adresi
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayLink {
    pub id: String,
    pub join: Option<String>,
}

fn enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn dec(s: &str) -> Option<String> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' {
            let h = std::str::from_utf8(b.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(h, 16).ok()?);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// Dünya klasörü adı ya da sunucu adresi güvenli mi (yol karakteri yok, makul uzunluk)
pub fn valid_join(join: &str) -> bool {
    if let Some(w) = join.strip_prefix("world:") {
        return !w.is_empty() && w.chars().count() <= 100 && w != "." && w != ".." && !w.contains(['/', '\\']) && !w.chars().any(|c| c.is_control());
    }
    !join.is_empty() && join.len() <= 100 && join.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':' | '_' | '[' | ']'))
}

pub fn play_url(id: &str, join: Option<&str>) -> String {
    let base = format!("westclient://oyna/{id}");
    match join {
        Some(j) if valid_join(j) => match j.strip_prefix("world:") {
            Some(w) => format!("{base}?dunya={}", enc(w)),
            None => format!("{base}?sunucu={}", enc(j)),
        },
        _ => base,
    }
}

/// westclient://oyna/<id>[?dunya=<klasör> | ?sunucu=<adres>]
pub fn parse(url: &str) -> Option<PlayLink> {
    let rest = url.strip_prefix("westclient://")?;
    let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let id = path.trim_end_matches('/').strip_prefix("oyna/")?;
    let ok = !id.is_empty() && id.len() <= 80 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return None;
    }
    let mut join = None;
    for kv in query.split('&') {
        let Some((k, v)) = kv.split_once('=') else { continue };
        let Some(v) = dec(v) else { continue };
        let cand = match k {
            "dunya" => format!("world:{v}"),
            "sunucu" => v,
            _ => continue,
        };
        if valid_join(&cand) {
            join = Some(cand);
        }
    }
    Some(PlayLink { id: id.to_string(), join })
}

fn desktop() -> Result<PathBuf> {
    let d = dirs::desktop_dir().or_else(|| dirs::home_dir().map(|h| h.join("Desktop"))).ok_or_else(|| AppError::msg(crate::i18n::t("Masaüstü klasörü bulunamadı")))?;
    std::fs::create_dir_all(&d)?;
    Ok(d)
}

/// Kısayolu masaüstüne yazar, dosya yolunu döndürür.
pub fn create(inst: &Instance, join: Option<&str>) -> Result<PathBuf> {
    let target = join.map(|j| j.strip_prefix("world:").unwrap_or(j)).map(|t| format!("{} - {t}", inst.name)).unwrap_or_else(|| inst.name.clone());
    let name = crate::paths::folder_name(&target);
    let url = play_url(&inst.id, join);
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
            format!("[Desktop Entry]\nType=Application\nName={}\nComment=West Client\nExec=xdg-open {}\nIcon={icon}\nTerminal=false\nCategories=Game;\n", target.replace('\n', " "), url.replace('%', "%%")),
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
        let p = |u: &str| parse(u).map(|l| (l.id, l.join));
        assert_eq!(p("westclient://oyna/hayatta-kalma"), Some(("hayatta-kalma".into(), None)));
        assert_eq!(p("westclient://oyna/abc/"), Some(("abc".into(), None)));
        assert_eq!(p("westclient://oyna/../x"), None);
        assert_eq!(p("westclient://katil/AB12CD34"), None);
    }

    #[test]
    fn world_and_server_links_roundtrip() {
        let u = play_url("a", Some("world:Yeni Dünya (2)"));
        assert_eq!(parse(&u).unwrap().join.as_deref(), Some("world:Yeni Dünya (2)"));
        let u = play_url("a", Some("play.example.net:25566"));
        assert_eq!(u, "westclient://oyna/a?sunucu=play.example.net%3A25566");
        assert_eq!(parse(&u).unwrap().join.as_deref(), Some("play.example.net:25566"));
    }

    #[test]
    fn rejects_unsafe_targets() {
        assert_eq!(parse("westclient://oyna/a?dunya=..%2F..%2Fetc").unwrap().join, None);
        assert_eq!(parse("westclient://oyna/a?dunya=%2E%2E").unwrap().join, None);
        assert_eq!(parse("westclient://oyna/a?sunucu=a%20b%3Bc").unwrap().join, None);
        assert!(!valid_join("world:a\\b"));
    }
}
