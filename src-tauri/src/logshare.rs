//! Log paylaşma (mclo.gs) ve destek için hata paketi (zip).
//! Her ikisinde de kişisel bilgiler (kullanıcı klasörü, erişim anahtarı) önce temizlenir.

use crate::content::manage;
use crate::error::{AppError, Result};
use crate::instance::Instance;
use crate::paths::Paths;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::PathBuf;

const API: &str = "https://api.mclo.gs/1/log";
/// mclo.gs sınırı: 10 MB ve 25.000 satır
const MAX_LINES: usize = 25_000;
const MAX_BYTES: usize = 9_000_000;

/// Metinden kişisel bilgileri siler: kullanıcı klasörü yolu, oturum anahtarı, e-posta adresleri.
pub fn redact(text: &str) -> String {
    let mut out = text.to_string();
    if let Some(home) = dirs::home_dir() {
        let h = home.display().to_string();
        if h.len() > 3 {
            out = out.replace(&h, "~");
            out = out.replace(&h.replace('\\', "/"), "~");
        }
    }
    for (re, to) in [
        (r"(?i)(--accessToken\s+)\S+", "${1}***"),
        (r"(?i)(--uuid\s+)\S+", "${1}***"),
        (r"(?i)(--xuid\s+)\S+", "${1}***"),
        (r"(?i)(--clientId\s+)\S+", "${1}***"),
        (r"(?i)token:[A-Za-z0-9._\-]{8,}(:[A-Za-z0-9\-]+)?", "token:***"),
        (r"[A-Za-z0-9._%+\-]+@[A-Za-z0-9.\-]+\.[A-Za-z]{2,}", "***@***"),
        (r"(?i)(Users[\\/])[^\\/\s:]+", "${1}~"),
    ] {
        if let Ok(r) = Regex::new(re) {
            out = r.replace_all(&out, to).into_owned();
        }
    }
    out
}

fn tail(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let from = lines.len().saturating_sub(MAX_LINES);
    let mut s = lines[from..].join("\n");
    if s.len() > MAX_BYTES {
        let mut cut = s.len() - MAX_BYTES;
        while !s.is_char_boundary(cut) {
            cut += 1;
        }
        s = s[cut..].to_string();
    }
    s
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Shared {
    pub url: String,
    pub id: String,
}

#[derive(Deserialize)]
struct Reply {
    success: bool,
    url: Option<String>,
    id: Option<String>,
    error: Option<String>,
}

/// Metni temizleyip mclo.gs'ye yükler; herkese açık, tahmin edilmesi zor bir bağlantı döner.
pub async fn upload(http: &crate::core::http::Http, text: &str) -> Result<Shared> {
    let body = tail(&redact(text));
    if body.trim().is_empty() {
        return Err(AppError::msg(crate::i18n::t("Paylaşılacak log boş.")));
    }
    let r: Reply = http.client.post(API).form(&[("content", body.as_str())]).send().await?.error_for_status()?.json().await?;
    match (r.success, r.url, r.id) {
        (true, Some(url), Some(id)) => Ok(Shared { url, id }),
        _ => Err(AppError::msg(r.error.unwrap_or_else(|| crate::i18n::t("Log yüklenemedi.")))),
    }
}

/// Destek paketi: log, son çökme raporu, ayarlar, mod listesi ve sistem bilgisi. Masaüstüne yazılır.
pub fn debug_pack(paths: &Paths, inst: &Instance, app_version: &str) -> Result<PathBuf> {
    let game = paths.instance_game_dir(&inst.id);
    let dir = dirs::desktop_dir().or_else(|| dirs::home_dir().map(|h| h.join("Desktop"))).unwrap_or_else(std::env::temp_dir);
    std::fs::create_dir_all(&dir)?;
    let stamp = chrono::Local::now().format("%Y-%m-%d_%H-%M");
    let file = dir.join(format!("West-hata-paketi_{}_{stamp}.zip", crate::paths::folder_name(&inst.name).replace(' ', "-")));

    let mut zw = zip::ZipWriter::new(std::fs::File::create(&file)?);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut put = |name: &str, content: &str| -> Result<()> {
        zw.start_file(name, opts)?;
        zw.write_all(redact(content).as_bytes())?;
        Ok(())
    };

    // Sistem ve paket bilgisi
    let hw = crate::java::jvm::hardware();
    let mut info = format!(
        "West Client {app_version}\nİşletim sistemi: {} {}\nİşlemci: {} ({} çekirdek)\nBellek: {} MB (boş {} MB)\n\nPaket: {}\nMinecraft: {}\nYükleyici: {:?} {}\nJava: {}\nBellek ayarı: {}\nEk JVM argümanları: {}\n",
        crate::util::os_name(),
        crate::util::os_arch(),
        hw.cpu_brand,
        hw.logical_cores,
        hw.total_memory_mb,
        hw.available_memory_mb,
        inst.name,
        inst.mc_version,
        inst.loader.kind,
        inst.loader.version.clone().unwrap_or_default(),
        inst.java_path.clone().unwrap_or_else(|| "otomatik".into()),
        inst.memory_mb.map(|m| format!("{m} MB")).unwrap_or_else(|| "otomatik".into()),
        inst.extra_jvm_args.join(" "),
    );
    let mods = manage::list(&paths.instance_dir(&inst.id), &game);
    info.push_str(&format!("\nİçerik ({} dosya):\n", mods.len()));
    for m in &mods {
        info.push_str(&format!("- [{}] {}{}\n", if m.enabled { "açık" } else { "kapalı" }, m.file, m.version.as_ref().map(|v| format!(" ({v})")).unwrap_or_default()));
    }
    put("bilgi.txt", &info)?;

    // Launcher'ın kendi günlüğü (açılış süreleri, önbellek ısıtma, hatalar)
    if let Ok(t) = std::fs::read_to_string(crate::logfile::path(&paths.root)) {
        let tail: Vec<&str> = t.lines().rev().take(3000).collect();
        put("launcher.log", &tail.into_iter().rev().collect::<Vec<_>>().join("\n"))?;
    }

    // En yeni log ve çökme raporu
    let logs = manage::logs(&game);
    for (label, want_crash) in [("latest.log", false), ("son-cokme-raporu.txt", true)] {
        let pick = if want_crash { logs.iter().find(|l| l.crash) } else { logs.iter().find(|l| !l.crash && l.path.ends_with("latest.log")).or_else(|| logs.iter().find(|l| !l.crash)) };
        if let Some(l) = pick {
            if let Ok(t) = manage::read_log(&game, &l.path) {
                put(label, &tail(&t))?;
            }
        }
    }
    // Ayarlar (oyun ayarları; parola/anahtar içermez)
    for f in ["options.txt", "optionsof.txt"] {
        if let Ok(t) = std::fs::read_to_string(game.join(f)) {
            put(f, &t)?;
        }
    }
    zw.finish()?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_emails() {
        let r = redact("args --accessToken eyJhbGciOi.abc --uuid 1234 name a.b@mail.com Session ID is token:abcdef123456:1111-2222");
        assert!(!r.contains("eyJhbGciOi"));
        assert!(!r.contains("a.b@mail.com"));
        assert!(!r.contains("abcdef123456"));
        assert!(r.contains("--accessToken ***"));
    }

    #[test]
    fn keeps_only_the_tail() {
        let text = (0..30_000).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
        assert_eq!(tail(&text).lines().count(), MAX_LINES);
        assert!(tail(&text).ends_with("29999"));
    }
}
