//! Her `@tr("…")` (ui/**/*.slint) ve `tr("…")` / `trf("…")` (src/**/*.rs) anahtarı EN ve DE sözlüklerinde bulunmalı.
//! Sözlükler: ../../src/i18n, ../west-core/i18n, i18n/<paket>.{en,de}.json (build.rs ile aynı kaynaklar).

use regex::Regex;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

fn walk(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            walk(&p, ext, out);
        } else if p.extension().and_then(|x| x.to_str()) == Some(ext) {
            out.push(p);
        }
    }
}

fn unescape(s: &str) -> String {
    let mut o = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            o.push(c);
            continue;
        }
        match it.next() {
            Some('n') => o.push('\n'),
            Some('t') => o.push('\t'),
            Some('r') => o.push('\r'),
            Some(c) => o.push(c),
            None => {}
        }
    }
    o
}

fn load(path: &Path, into: &mut HashMap<String, String>) {
    if let Ok(s) = std::fs::read_to_string(path) {
        let m: HashMap<String, String> = serde_json::from_str(&s).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        into.extend(m);
    }
}

fn dict(lang: &str) -> HashMap<String, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut d = HashMap::new();
    load(&root.join(format!("../../src/i18n/{lang}.json")), &mut d);
    load(&root.join(format!("../west-core/i18n/{lang}.json")), &mut d);
    if let Ok(rd) = std::fs::read_dir(root.join("i18n")) {
        for e in rd.flatten() {
            let p = e.path();
            if p.file_name().and_then(|n| n.to_str()).map(|n| n.ends_with(&format!(".{lang}.json"))).unwrap_or(false) {
                load(&p, &mut d);
            }
        }
    }
    d
}

fn keys() -> BTreeSet<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let slint = Regex::new(r#"@tr\(\s*"((?:[^"\\]|\\.)*)""#).unwrap();
    let rust = Regex::new(r#"(?:^|[^A-Za-z0-9_])trf?\(\s*"((?:[^"\\]|\\.)*)""#).unwrap();
    let mut found = BTreeSet::new();
    let mut files = Vec::new();
    walk(&root.join("ui"), "slint", &mut files);
    for f in &files {
        let src: String = std::fs::read_to_string(f).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for c in slint.captures_iter(&src) {
            found.insert(unescape(&c[1]));
        }
    }
    files.clear();
    walk(&root.join("src"), "rs", &mut files);
    for f in &files {
        let src: String = std::fs::read_to_string(f).unwrap().lines().filter(|l| !l.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n");
        for c in rust.captures_iter(&src) {
            found.insert(unescape(&c[1]));
        }
    }
    for f in &files {
        let src = std::fs::read_to_string(f).unwrap();
        for k in dynamic_keys(&src) {
            found.insert(k);
        }
    }
    found
}

/// Değişkenle çağrılan `tr(x)` / `trf(x, ..)` için: çağrının içindeki metinler ve
/// `// tr-keys-begin` … `// tr-keys-end` aralığındaki tüm metinler anahtardır.
fn dynamic_keys(src: &str) -> Vec<String> {
    let lit = Regex::new(r#""((?:[^"\\]|\\.)*)""#).unwrap();
    let call = Regex::new(r#"(?:^|[^A-Za-z0-9_])trf?\("#).unwrap();
    let mut out = Vec::new();
    let b = src.as_bytes();
    for m in call.find_iter(src) {
        let start = m.end();
        if src[start..].trim_start().starts_with('"') {
            continue;
        }
        let (mut depth, mut i, mut in_str) = (1, start, false);
        while i < b.len() && depth > 0 {
            match b[i] {
                b'\\' if in_str => i += 1,
                b'"' => in_str = !in_str,
                b'(' if !in_str => depth += 1,
                b')' if !in_str => depth -= 1,
                _ => {}
            }
            i += 1;
        }
        for c in lit.captures_iter(&src[start..i.min(src.len())]) {
            if !c[1].is_empty() {
                out.push(unescape(&c[1]));
            }
        }
    }
    // `// tr-keys-begin [i,j]`: aralıktaki her satırdan (verilmişse yalnızca i. ve j.) metinler anahtardır
    let mut inside: Option<Vec<usize>> = None;
    for line in src.lines() {
        let t = line.trim();
        if let Some(arg) = t.strip_prefix("// tr-keys-begin") {
            inside = Some(arg.split(',').filter_map(|x| x.trim().parse().ok()).collect());
            continue;
        }
        if t.starts_with("// tr-keys-end") {
            inside = None;
            continue;
        }
        if let Some(idx) = &inside {
            for (n, c) in lit.captures_iter(line).enumerate() {
                if (idx.is_empty() || idx.contains(&n)) && !c[1].is_empty() {
                    out.push(unescape(&c[1]));
                }
            }
        }
    }
    out
}

#[test]
fn every_key_has_en_and_de() {
    let (en, de) = (dict("en"), dict("de"));
    let mut missing = Vec::new();
    for k in keys() {
        for (lang, d) in [("en", &en), ("de", &de)] {
            if !d.contains_key(&k) {
                missing.push(format!("[{lang}] {k}"));
            }
        }
    }
    for m in &missing {
        println!("EKSİK ÇEVİRİ: {m}");
    }
    assert!(missing.is_empty(), "{} eksik çeviri anahtarı", missing.len());
}
