//! Hata raporları. Yalnızca Ayarlar → "Hata raporu gönder" açıksa gider; varsayılan kapalıdır.
//!
//! Gönderilen: hatanın türü ve yığın izi, West Client / Minecraft / yükleyici sürümü, işletim sistemi.
//! Gönderilmeyen: oyuncu adı, hesap, IP, dosya yolları, paket, dünya ve sunucu adları, günlük dosyaları.
//! Raporlar Supabase'te `report_crash` ile yalnızca yazılır (supabase/crash_reports.sql); kimse uygulamadan okuyamaz.

use crate::state::AppState;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Bir oturumda en fazla bu kadar farklı rapor
const MAX_PER_SESSION: usize = 10;
const MAX_FRAMES: usize = 14;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Report {
    /// "game" | "ui" | "app"
    pub kind: String,
    pub title: String,
    pub stack: String,
    pub app: String,
    pub os: String,
    pub mc: Option<String>,
    pub loader: Option<String>,
}

static SENT: Lazy<Mutex<HashSet<String>>> = Lazy::new(Default::default);
static PATHS: Lazy<Regex> = Lazy::new(|| Regex::new(r#"(?:[A-Za-z]:[\\/]|\\\\|~[\\/]|/(?:home|Users|root|mnt|media|tmp|opt|var)/)[^"'<>|\r\n\t:()]*"#).unwrap());
static ADDRS: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b\d{1,3}(?:\.\d{1,3}){3}(?::\d+)?\b|(?i)\b(?:https?|wss?|ftp)://\S+").unwrap());
static DOTTED: Lazy<Regex> = Lazy::new(|| Regex::new(r"[\w$-]+(?:\.[\w$-]+)+").unwrap());
static QUOTED: Lazy<Regex> = Lazy::new(|| Regex::new(r#""[^"\r\n]*"|'[^'\r\n]{2,}'"#).unwrap());

/// Kişisel olabilecek her şeyi siler: yollar, adresler, e-posta, anahtarlar ve tırnak içindeki adlar.
fn scrub(text: &str) -> String {
    let t = crate::logshare::redact(text);
    // Adresler önce: yol kalıbı boşluklu klasör adlarını da yuttuğu için bağlantıyı yarım bırakabilir
    let t = ADDRS.replace_all(&t, "<adres>");
    let t = PATHS.replace_all(&t, "<yol>");
    QUOTED.replace_all(&t, "\"…\"").into_owned()
}

/// Başlıktaki sunucu adları ("oyun.example.com"). Sınıf adları büyük harf, dosya adları uzantı taşır; onlar kalır.
fn scrub_hosts(text: &str) -> String {
    DOTTED
        .replace_all(text, |c: &regex::Captures| {
            let w = &c[0];
            let code = w.contains(|ch: char| ch.is_uppercase() || ch == '$' || ch == '_') || !w.contains(char::is_alphabetic);
            let file = [".json", ".jar", ".java", ".rs", ".ts", ".tsx", ".js", ".dat", ".toml"].iter().any(|e| w.ends_with(e));
            if code || file { w.to_string() } else { "<adres>".into() }
        })
        .into_owned()
}

/// Bu bilgisayardaki oyuncu ve paket adları, metinde geçiyorsa silinir
fn hide_names(text: &str, names: &[String]) -> String {
    let mut out = text.to_string();
    for n in names.iter().filter(|n| n.chars().count() >= 3) {
        if let Ok(r) = Regex::new(&format!(r"(?i)(^|[^\w.]){}($|[^\w.])", regex::escape(n))) {
            out = r.replace_all(&out, "${1}<ad>${2}").into_owned();
        }
    }
    out
}

fn known_names(state: &AppState) -> Vec<String> {
    let mut v: Vec<String> = crate::accounts::AccountStore::load(&state.paths.accounts_file()).accounts.into_iter().map(|a| a.username).collect();
    v.extend(crate::instance::InstanceManager::new(&state.paths).list().unwrap_or_default().into_iter().map(|i| i.name));
    v
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn os() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}

fn report(kind: &str, title: &str, stack: &str) -> Report {
    Report {
        kind: kind.into(),
        title: cut(&scrub_hosts(&scrub(title)), 300),
        stack: cut(&scrub(stack), 4000),
        app: env!("CARGO_PKG_VERSION").into(),
        os: os(),
        mc: None,
        loader: None,
    }
}

/// Çökme metninden: hatanın kendisi ve ilk kod satırları. Raporun geri kalanı (sistem bilgisi, mod listesi, adlar) alınmaz.
fn from_game(text: &str) -> Option<Report> {
    use crate::crash::fingerprint::{from_text, Fingerprint};
    let title = match from_text(text, false) {
        Fingerprint::Exception { class, message } if message.is_empty() => class,
        Fingerprint::Exception { class, message } => format!("{class}: {message}"),
        Fingerprint::Dependency { message } => message,
        Fingerprint::Hang | Fingerprint::Unknown => return None,
    };
    let class = title.split(':').next().unwrap_or("");
    // Asıl hatanın son geçtiği yerden sonraki kod satırları
    let from = text.rfind(class).unwrap_or(0);
    let stack: Vec<&str> = text[from..].lines().skip(1).map(str::trim).skip_while(|l| !l.starts_with("at ")).take_while(|l| l.starts_with("at ")).take(MAX_FRAMES).collect();
    Some(report("game", &title, &stack.join("\n")))
}

async fn send(state: &AppState, mut r: Report) {
    if !state.settings.read().crash_reports || !crate::cloud::configured() {
        return;
    }
    let names = known_names(state);
    r.title = hide_names(&r.title, &names);
    r.stack = hide_names(&r.stack, &names);
    {
        let mut sent = SENT.lock();
        if sent.len() >= MAX_PER_SESSION || !sent.insert(format!("{}|{}", r.kind, r.title)) {
            return;
        }
    }
    let body = serde_json::json!({ "p_report": r });
    if let Err(e) = crate::cloud::api(&state.http, &state.paths.root, "POST", "/rest/v1/rpc/report_crash", &[], Some(body), None).await {
        tracing::info!("hata raporu gönderilemedi: {e}");
    }
}

/// Oyun çöktü
pub async fn game(state: &AppState, game_dir: PathBuf, mc: String, loader: String) {
    if !state.settings.read().crash_reports {
        return;
    }
    let read = tokio::task::spawn_blocking(move || {
        let (_, p) = crate::crash::analyze::find_report(&game_dir, None, std::time::Duration::from_secs(90))?;
        from_game(&String::from_utf8_lossy(&std::fs::read(p).ok()?))
    });
    if let Ok(Some(mut r)) = read.await {
        r.mc = Some(mc);
        r.loader = Some(loader);
        send(state, r).await;
    }
}

/// Arayüz hatası ("[bileşen] Error: … \n yığın")
pub async fn ui(state: &AppState, message: &str) {
    let (title, stack) = message.split_once('\n').unwrap_or((message, ""));
    send(state, report("ui", title, stack)).await;
}

// ───── launcher'ın kendi çökmesi: o an gönderilemez, dosyaya yazılır, sonraki açılışta gönderilir ─────

fn pending(root: &Path) -> PathBuf {
    crate::paths::config_dir(root).join("son-cokme.txt")
}

pub fn install_panic_hook(root: &Path) {
    let file = pending(root);
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = std::fs::write(&file, format!("{info}\n{}", std::backtrace::Backtrace::force_capture()));
        tracing::error!("beklenmeyen hata: {info}");
        before(info);
    }));
}

pub async fn flush(state: &AppState) {
    let file = pending(&state.paths.root);
    let Ok(text) = std::fs::read_to_string(&file) else { return };
    let _ = std::fs::remove_file(&file);
    let (title, stack) = text.split_once('\n').unwrap_or((&text, ""));
    send(state, report("app", title, stack)).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    const CRASH: &str = "---- Minecraft Crash Report ----\nDescription: Ticking entity\n\njava.lang.IllegalStateException: Dünya \"Ali'nin Evi\" C:\\Users\\Ali Veli\\AppData\\x.dat 192.168.1.20:25565 açılamadı\n\tat knot//com.example.Mod.tick(Mod.java:12)\n\tat net.minecraft.class_1.a(class_1.java:3)\n\n-- System Details --\nPlayer: AliVeli\nServer: oyun.example.com\n";

    #[test]
    fn game_report_has_the_error_and_nothing_personal() {
        let r = from_game(CRASH).unwrap();
        assert!(r.title.starts_with("java.lang.IllegalStateException"), "{}", r.title);
        assert_eq!(r.stack.lines().count(), 2);
        assert!(r.stack.contains("com.example.Mod.tick"));
        let all = serde_json::to_string(&r).unwrap();
        for secret in ["Ali", "Evi", "192.168", "oyun.example.com", "AppData"] {
            assert!(!all.contains(secret), "{secret} sızdı: {all}");
        }
    }

    #[test]
    fn scrubs_paths_addresses_and_names() {
        let s = scrub("open /home/veli/West Launcher/a.json failed https://x.y/z?k=1 veli@example.com 'Gizli Dünya'");
        for secret in ["veli", "West Launcher", "x.y", "Gizli"] {
            assert!(!s.contains(secret), "{s}");
        }
    }

    #[test]
    fn hides_servers_players_and_packs_but_keeps_code() {
        let t = scrub_hosts("java.net.UnknownHostException: oyun.example.com (fabric.mixins.json) 1.21.11");
        assert_eq!(t, "java.net.UnknownHostException: <adres> (fabric.mixins.json) 1.21.11");
        let t = hide_names("Player AliVeli left Köy Projesi; com.AliVeli.Mod", &["AliVeli".into(), "Köy Projesi".into(), "Al".into()]);
        assert_eq!(t, "Player <ad> left <ad>; com.AliVeli.Mod");
    }

    #[test]
    fn unreadable_crash_sends_nothing() {
        assert_eq!(from_game("her şey yolunda"), None);
    }

    #[test]
    fn off_by_default() {
        assert!(!crate::settings::Settings::default().crash_reports);
    }
}
