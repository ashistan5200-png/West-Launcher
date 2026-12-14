//! Veri paketleri (datapack): `saves/<dünya>/datapacks/` altındaki zip ve klasörler.
//! Kapalı paketin adı `.disabled` ile biter; oyun onu görmez.

use super::{modrinth, ContentHit, SearchQuery};
use crate::core::http::{DownloadTask, Http};
use crate::error::{AppError, Result};
use serde::Serialize;
use std::io::Read;
use std::path::{Path, PathBuf};

const DISABLED: &str = ".disabled";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataPack {
    /// Klasördeki gerçek ad (".disabled" dahil olabilir)
    pub file: String,
    pub name: String,
    pub enabled: bool,
    pub dir: bool,
    pub size: u64,
    /// pack.mcmeta içindeki açıklama
    pub description: Option<String>,
}

fn world_dir(game: &Path, world: &str) -> Result<PathBuf> {
    if world.is_empty() || world.contains(['/', '\\']) || world.contains("..") {
        return Err(AppError::msg(crate::i18n::t("Geçersiz dünya")));
    }
    let p = game.join("saves").join(world);
    if !p.join("level.dat").exists() {
        return Err(AppError::msg(crate::i18n::t("Dünya bulunamadı")));
    }
    Ok(p.join("datapacks"))
}

fn safe_name(name: &str) -> Result<&str> {
    if name.is_empty() || name.contains(['/', '\\']) || name.contains("..") || name.starts_with('.') {
        return Err(AppError::msg(crate::i18n::t("Geçersiz dosya adı")));
    }
    Ok(name)
}

fn text_of(v: &serde_json::Value) -> String {
    match v {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(a) => a.iter().map(text_of).collect::<Vec<_>>().join(""),
        serde_json::Value::Object(o) => o.get("text").map(text_of).unwrap_or_default(),
        _ => String::new(),
    }
}

fn description(meta: &[u8]) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(meta.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(meta)).ok()?;
    let t = text_of(v.get("pack")?.get("description")?);
    let t = t.replace('\n', " ");
    // § renk kodlarını temizle
    let mut out = String::new();
    let mut skip = false;
    for c in t.chars() {
        if skip {
            skip = false;
        } else if c == '§' {
            skip = true;
        } else {
            out.push(c);
        }
    }
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

fn read_meta(path: &Path, dir: bool) -> Option<Vec<u8>> {
    if dir {
        return std::fs::read(path.join("pack.mcmeta")).ok();
    }
    let mut z = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let f = z.by_name("pack.mcmeta").ok()?;
    let mut b = Vec::new();
    f.take(1 << 20).read_to_end(&mut b).ok()?;
    Some(b)
}

pub fn list(game: &Path, world: &str) -> Result<Vec<DataPack>> {
    let dir = world_dir(game, world)?;
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(&dir) else { return Ok(out) };
    for e in rd.flatten() {
        let file = e.file_name().to_string_lossy().to_string();
        if file.starts_with('.') {
            continue;
        }
        let enabled = !file.ends_with(DISABLED);
        let base = file.trim_end_matches(DISABLED).to_string();
        let p = e.path();
        let is_dir = p.is_dir();
        if !is_dir && !base.to_lowercase().ends_with(".zip") {
            continue;
        }
        let size = if is_dir { crate::util::dir_size(&p) } else { e.metadata().map(|m| m.len()).unwrap_or(0) };
        let name = base.trim_end_matches(".zip").trim_end_matches(".ZIP").to_string();
        out.push(DataPack { description: read_meta(&p, is_dir).and_then(|m| description(&m)), file, name, enabled, dir: is_dir, size });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

/// Yerel bir zip ya da klasörü dünyaya ekler (pack.mcmeta içermeli)
pub fn add(game: &Path, world: &str, src: &Path) -> Result<String> {
    let dir = world_dir(game, world)?;
    let is_dir = src.is_dir();
    if read_meta(src, is_dir).is_none() {
        return Err(AppError::msg(crate::i18n::t("Bu bir veri paketi değil: pack.mcmeta bulunamadı.")));
    }
    let name = src.file_name().map(|n| n.to_string_lossy().to_string()).ok_or_else(|| AppError::msg(crate::i18n::t("Geçersiz dosya adı")))?;
    let name = safe_name(&name)?.to_string();
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(&name);
    if dest.exists() {
        return Err(AppError::msg(crate::i18n::tf("\"{0}\" zaten ekli.", &[&name])));
    }
    if is_dir {
        crate::util::copy_dir_filtered(src, &dest, &[])?;
    } else {
        std::fs::copy(src, &dest)?;
    }
    Ok(name)
}

pub fn remove(game: &Path, world: &str, file: &str) -> Result<()> {
    let p = world_dir(game, world)?.join(safe_name(file)?);
    if p.is_dir() {
        std::fs::remove_dir_all(p)?;
    } else {
        std::fs::remove_file(p)?;
    }
    Ok(())
}

pub fn set_enabled(game: &Path, world: &str, file: &str, enabled: bool) -> Result<()> {
    let dir = world_dir(game, world)?;
    let cur = dir.join(safe_name(file)?);
    let base = file.trim_end_matches(DISABLED);
    let to = if enabled { dir.join(base) } else { dir.join(format!("{base}{DISABLED}")) };
    if cur != to {
        std::fs::rename(cur, to)?;
    }
    Ok(())
}

/// Modrinth'te veri paketi ara
pub async fn search(http: &Http, query: &str, game_version: &str) -> Result<Vec<ContentHit>> {
    let q = SearchQuery { query: query.trim().to_string(), game_version: Some(game_version.to_string()), limit: Some(12), sort: Some("downloads".into()), ..Default::default() };
    Ok(modrinth::search_type(http, "datapack", &q).await?.0)
}

/// Modrinth'ten en uyumlu sürümü indirip dünyaya ekler; eklenen dosya adını döndürür
pub async fn install(http: &Http, game: &Path, world: &str, project_id: &str, game_version: &str) -> Result<String> {
    let dir = world_dir(game, world)?;
    let v = modrinth::best_version(http, project_id, game_version, Some("datapack")).await?;
    let f = v.primary_file().ok_or_else(|| AppError::msg(crate::i18n::t("Bu sürümde indirilecek dosya yok.")))?;
    let name = safe_name(&f.filename)?.to_string();
    if !name.to_lowercase().ends_with(".zip") {
        return Err(AppError::msg(crate::i18n::t("Bu bir veri paketi değil: pack.mcmeta bulunamadı.")));
    }
    std::fs::create_dir_all(&dir)?;
    http.download(&DownloadTask { url: f.url.clone(), path: dir.join(&name), sha1: f.hashes.get("sha1").cloned(), size: Some(f.size) }).await?;
    Ok(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, with_meta: bool) {
        let mut zw = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        zw.start_file(if with_meta { "pack.mcmeta" } else { "readme.txt" }, o).unwrap();
        zw.write_all(r#"{"pack":{"pack_format":48,"description":[{"text":"§aGüzel "},"paket"]}}"#.as_bytes()).unwrap();
        zw.finish().unwrap();
    }

    #[test]
    fn add_toggle_and_remove() {
        let tmp = std::env::temp_dir().join(format!("west-dp-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let game = tmp.join("game");
        std::fs::create_dir_all(game.join("saves/Dunya")).unwrap();
        std::fs::write(game.join("saves/Dunya/level.dat"), b"x").unwrap();
        let good = tmp.join("guzel.zip");
        let bad = tmp.join("kotu.zip");
        make_zip(&good, true);
        make_zip(&bad, false);

        assert!(add(&game, "Dunya", &bad).is_err());
        assert_eq!(add(&game, "Dunya", &good).unwrap(), "guzel.zip");
        assert!(add(&game, "Dunya", &good).is_err());

        let l = list(&game, "Dunya").unwrap();
        assert_eq!(l.len(), 1);
        assert!(l[0].enabled);
        assert_eq!(l[0].description.as_deref(), Some("Güzel paket"));

        set_enabled(&game, "Dunya", "guzel.zip", false).unwrap();
        let l = list(&game, "Dunya").unwrap();
        assert_eq!((l[0].file.as_str(), l[0].enabled, l[0].name.as_str()), ("guzel.zip.disabled", false, "guzel"));
        set_enabled(&game, "Dunya", "guzel.zip.disabled", true).unwrap();
        assert!(list(&game, "Dunya").unwrap()[0].enabled);

        assert!(remove(&game, "Dunya", "../x").is_err());
        remove(&game, "Dunya", "guzel.zip").unwrap();
        assert!(list(&game, "Dunya").unwrap().is_empty());
        assert!(list(&game, "../x").is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
