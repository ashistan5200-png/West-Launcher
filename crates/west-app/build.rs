//! Slint derlemesi + çeviriler. Türkçe metin anahtardır; EN/DE sözlükleri `.po` dosyalarına çevrilip Slint'e gömülür.
//!
//! Sözlük kaynakları (sonraki kaynak öncekini ezer):
//!   1. ../../src/i18n/{en,de}.json          klasik arayüzün metinleri
//!   2. ../west-core/i18n/{en,de}.json       çekirdek mesajları
//!   3. i18n/<paket>.{en,de}.json            her paket kendi dosyasını ekler (çakışma olmaz)

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn load(path: &Path, into: &mut BTreeMap<String, String>) {
    println!("cargo:rerun-if-changed={}", path.display());
    let Ok(src) = std::fs::read_to_string(path) else { return };
    let map: BTreeMap<String, String> = serde_json::from_str(&src).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    into.extend(map);
}

fn escape(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            '"' => o.push_str("\\\""),
            '\n' => o.push_str("\\n"),
            '\r' => o.push_str("\\r"),
            '\t' => o.push_str("\\t"),
            c => o.push(c),
        }
    }
    o
}

fn write_po(out: &Path, lang: &str, dict: &BTreeMap<String, String>) {
    let dir = out.join("tr").join(lang).join("LC_MESSAGES");
    std::fs::create_dir_all(&dir).unwrap();
    let mut po = format!("msgid \"\"\nmsgstr \"\"\n\"Content-Type: text/plain; charset=UTF-8\\n\"\n\"Language: {lang}\\n\"\n\n");
    for (k, v) in dict {
        if k.is_empty() || v.is_empty() {
            continue;
        }
        po.push_str(&format!("msgid \"{}\"\nmsgstr \"{}\"\n\n", escape(k), escape(v)));
    }
    std::fs::write(dir.join("west-app.po"), po).unwrap();
}

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let pkg_dir = manifest.join("i18n");
    println!("cargo:rerun-if-changed={}", pkg_dir.display());
    for lang in ["en", "de"] {
        let mut dict = BTreeMap::new();
        load(&manifest.join(format!("../../src/i18n/{lang}.json")), &mut dict);
        load(&manifest.join(format!("../west-core/i18n/{lang}.json")), &mut dict);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&pkg_dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.ends_with(&format!(".{lang}.json"))).unwrap_or(false))
            .collect();
        files.sort();
        for f in files {
            load(&f, &mut dict);
        }
        write_po(&out, lang, &dict);
        // çalışma zamanı sözlüğü (src/i18n.rs `tr`)
        std::fs::write(out.join(format!("app-{lang}.json")), serde_json::to_string(&dict).unwrap()).unwrap();
    }

    let cfg = slint_build::CompilerConfiguration::new()
        .with_bundled_translations(out.join("tr"))
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/app.slint", cfg).unwrap();

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../src-tauri/icons/icon.ico");
            res.set("ProductName", "West Client");
            res.set("FileDescription", "West Client");
            res.compile().unwrap();
        }
    }
}
