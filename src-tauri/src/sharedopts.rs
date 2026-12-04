//! Ortak oyun ayarları: tuş atamaları, fare, ses, görüntü ve dil bütün paketlerde aynı kalır.
//! Seçilen gruplar `Ayarlar/ortak-oyun-ayarlari.txt` dosyasında tutulur; oyun açılmadan önce paketin
//! options.txt dosyasına yazılır, oyun kapanınca oradaki son değerler geri okunur.

use crate::paths::Paths;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub const GROUPS: [&str; 5] = ["keys", "mouse", "sound", "video", "language"];

const MOUSE: &[&str] = &["mouseSensitivity", "invertYMouse", "rawMouseInput", "mouseWheelSensitivity", "discrete_mouse_scroll", "touchscreen", "toggleCrouch", "toggleSprint", "autoJump"];
const SOUND: &[&str] = &["soundDevice", "showSubtitles", "directionalAudio"];
const VIDEO: &[&str] = &[
    "fov", "gamma", "guiScale", "renderDistance", "simulationDistance", "maxFps", "enableVsync", "fullscreen", "graphicsMode",
    "renderClouds", "particles", "entityDistanceScaling", "biomeBlendRadius", "fovEffectScale", "screenEffectScale",
    "damageTiltStrength", "entityShadows", "ao", "bobView", "darkMojangStudiosBackground", "hideLightningFlashes", "menuBackgroundBlurriness",
];
const LANGUAGE: &[&str] = &["lang", "forceUnicodeFont", "chatScale", "chatOpacity", "chatWidth", "chatHeightFocused", "chatHeightUnfocused", "textBackgroundOpacity"];

/// Ayar anahtarının grubu
pub fn group_of(key: &str) -> Option<&'static str> {
    if key.starts_with("key_") {
        Some("keys")
    } else if key.starts_with("soundCategory_") || SOUND.contains(&key) {
        Some("sound")
    } else if MOUSE.contains(&key) {
        Some("mouse")
    } else if VIDEO.contains(&key) {
        Some("video")
    } else if LANGUAGE.contains(&key) {
        Some("language")
    } else {
        None
    }
}

fn parse(text: &str) -> Vec<(String, String)> {
    text.lines().filter_map(|l| l.split_once(':').map(|(k, v)| (k.to_string(), v.to_string()))).filter(|(k, _)| !k.is_empty()).collect()
}

/// `text` içindeki anahtarları `values` ile değiştirir, olmayanları sona ekler; diğer satırlar aynen kalır.
pub fn merge(text: &str, values: &[(String, String)]) -> String {
    let map: HashMap<&str, &str> = values.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let mut seen = std::collections::HashSet::new();
    let mut out: Vec<String> = text
        .lines()
        .map(|l| match l.split_once(':') {
            Some((k, _)) if map.contains_key(k) => {
                seen.insert(k.to_string());
                format!("{k}:{}", map[k])
            }
            _ => l.to_string(),
        })
        .collect();
    for (k, v) in values {
        if !seen.contains(k) {
            out.push(format!("{k}:{v}"));
        }
    }
    let mut s = out.join("\n");
    s.push('\n');
    s
}

fn pick(text: &str, groups: &[String]) -> Vec<(String, String)> {
    parse(text).into_iter().filter(|(k, _)| group_of(k).is_some_and(|g| groups.iter().any(|x| x == g))).collect()
}

fn store(paths: &Paths) -> PathBuf {
    paths.config().join("ortak-oyun-ayarlari.txt")
}

fn options(game: &Path) -> PathBuf {
    game.join("options.txt")
}

/// Oyun açılmadan önce: ortak değerleri paketin options.txt dosyasına yaz
pub fn apply(paths: &Paths, groups: &[String], game: &Path) {
    if groups.is_empty() {
        return;
    }
    let Ok(shared) = std::fs::read_to_string(store(paths)) else { return };
    let values = pick(&shared, groups);
    if values.is_empty() {
        return;
    }
    let current = std::fs::read_to_string(options(game)).unwrap_or_default();
    let _ = std::fs::write(options(game), merge(&current, &values));
}

/// Oyun kapanınca: paketteki son değerleri ortak dosyaya al (oyunda değiştirilen ayar her pakete geçer)
pub fn capture(paths: &Paths, groups: &[String], game: &Path) {
    if groups.is_empty() {
        return;
    }
    let Ok(text) = std::fs::read_to_string(options(game)) else { return };
    let values = pick(&text, groups);
    if values.is_empty() {
        return;
    }
    let shared = std::fs::read_to_string(store(paths)).unwrap_or_default();
    let _ = std::fs::create_dir_all(paths.config());
    let _ = std::fs::write(store(paths), merge(&shared, &values));
}

/// Bir paketin ayarlarını (seçilen gruplar) başka paketlere kopyalar; ortak dosya da bu değerlerle güncellenir.
/// Kopyalanan paket sayısını döndürür.
pub fn copy(paths: &Paths, groups: &[String], from: &Path, to: &[PathBuf]) -> std::io::Result<usize> {
    let text = std::fs::read_to_string(options(from))?;
    let values = pick(&text, groups);
    let mut n = 0;
    for game in to {
        if game == from {
            continue;
        }
        let current = std::fs::read_to_string(options(game)).unwrap_or_default();
        std::fs::create_dir_all(game)?;
        std::fs::write(options(game), merge(&current, &values))?;
        n += 1;
    }
    let shared = std::fs::read_to_string(store(paths)).unwrap_or_default();
    let _ = std::fs::create_dir_all(paths.config());
    std::fs::write(store(paths), merge(&shared, &values))?;
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_only_selected_groups() {
        let a = "version:3955\nfov:0.5\nkey_key.jump:key.keyboard.space\nsoundCategory_music:0.2\nlastServer:x\n";
        let b = "version:4189\nfov:0.0\nkey_key.jump:key.keyboard.j\nsoundCategory_music:1.0\n";
        let v = pick(a, &["keys".into(), "video".into()]);
        let m = merge(b, &v);
        assert!(m.contains("version:4189"), "sürüm satırına dokunulmaz");
        assert!(m.contains("fov:0.5") && m.contains("key_key.jump:key.keyboard.space"));
        assert!(m.contains("soundCategory_music:1.0"), "seçilmeyen grup aynı kalır");
        assert!(!m.contains("lastServer"));
        assert_eq!(group_of("soundCategory_master"), Some("sound"));
        assert_eq!(group_of("lastServer"), None);
    }
}
