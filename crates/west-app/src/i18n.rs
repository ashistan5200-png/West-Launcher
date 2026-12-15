//! Çeviri: Türkçe metin anahtardır. Arayüzde `@tr("…")`, Rust'ta `tr("…")` / `trf("… {0}", &[..])`.
//! Önce bu uygulamanın sözlükleri (build.rs birleştirir), bulunamazsa çekirdeğin sözlüğü, o da yoksa metin olduğu gibi kalır.

use std::collections::HashMap;
use std::fmt::Display;
use std::sync::OnceLock;

fn parse(src: &str) -> HashMap<String, String> {
    serde_json::from_str(src).unwrap_or_default()
}

fn dict(lang: &str) -> Option<&'static HashMap<String, String>> {
    static EN: OnceLock<HashMap<String, String>> = OnceLock::new();
    static DE: OnceLock<HashMap<String, String>> = OnceLock::new();
    match lang {
        "en" => Some(EN.get_or_init(|| parse(include_str!(concat!(env!("OUT_DIR"), "/app-en.json"))))),
        "de" => Some(DE.get_or_init(|| parse(include_str!(concat!(env!("OUT_DIR"), "/app-de.json"))))),
        _ => None,
    }
}

/// Metni seçili dile çevir
pub fn tr(s: &str) -> String {
    match dict(&west_core::i18n::lang()).and_then(|d| d.get(s)) {
        Some(t) => t.clone(),
        None => west_core::i18n::t(s),
    }
}

/// Değişkenli metin: {0}, {1}… yer tutucuları sırayla doldurulur
pub fn trf(s: &str, args: &[&dyn Display]) -> String {
    let mut out = tr(s);
    for (i, a) in args.iter().enumerate() {
        out = out.replace(&format!("{{{i}}}"), &a.to_string());
    }
    out
}

/// Dili uygular: Rust sözlükleri ve Slint'in gömülü çevirileri. "tr" ya da bilinmeyen dil → kaynak (Türkçe) metin
pub fn apply_lang(lang: &str) {
    let l = match lang {
        "en" | "de" => lang,
        _ => "tr",
    };
    west_core::i18n::set_lang(l);
    let _ = slint::select_bundled_translation(if l == "tr" { "" } else { l });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translates_and_falls_back() {
        apply_lang("en");
        assert_eq!(tr("Ayarlar"), "Settings");
        let unknown = String::from("bu metin sözlükte yok");
        assert_eq!(tr(&unknown), unknown);
        apply_lang("de");
        assert_eq!(tr("Galeri"), "Galerie");
        apply_lang("tr");
        assert_eq!(tr("Ayarlar"), "Ayarlar");
    }
}
