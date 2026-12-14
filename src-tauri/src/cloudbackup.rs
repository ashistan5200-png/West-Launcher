//! Bulut yedeği: paketler ve dünyalar West hesabına yedeklenir, başka bilgisayarda geri yüklenir
//! (supabase/cloud_backup.sql).
//!
//! - Paket: mod listesi (Modrinth kimlikleri), sürüm, yükleyici, bellek/JVM ayarları ve küçük
//!   ayar dosyaları (config/, options.txt, servers.dat). Modlar yeniden Modrinth'ten iner.
//! - Dünya: saves/<dünya> klasörünün sıkıştırılmış hâli (en fazla 50 MB).

use crate::error::{AppError, Result};
use crate::instance::{Instance, InstanceManager, Loader, NewInstance};
use crate::setshare::SharedSet;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const FILE_LIMIT: u64 = 50 * 1024 * 1024;
pub const QUOTA: u64 = 250 * 1024 * 1024;
/// Paket yedeğine giren ayar dosyalarının toplam sınırı
const CONFIG_LIMIT: u64 = 20 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudItem {
    pub id: String,
    /// "instance" ya da "world"
    pub kind: String,
    pub instance_key: String,
    pub instance_name: String,
    pub world: Option<String>,
    pub mc: String,
    pub loader: String,
    pub size: u64,
    pub updated_at: String,
    /// Bu bilgisayarda aynı kimlikte instance var mı
    pub local: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CloudList {
    pub items: Vec<CloudItem>,
    pub used: u64,
    pub limit: u64,
}

/// Paket yedeğinin içeriği (manifest sütunu)
#[derive(Debug, Clone, Serialize, Deserialize)]
struct InstanceManifest {
    set: SharedSet,
    memory_mb: Option<u32>,
    #[serde(default)]
    extra_jvm_args: Vec<String>,
    resolution: Option<(u32, u32)>,
    group: Option<String>,
}

fn friendly(e: AppError) -> AppError {
    let m = e.to_string();
    if m.contains("quota exceeded") {
        return AppError::msg(crate::i18n::t("Bulut yedeği alanın doldu (250 MB). Eski yedekleri silip tekrar dene."));
    }
    if m.contains("cloud_backups") && (m.contains("does not exist") || m.contains("schema cache") || m.contains("supabase/social.sql")) {
        return AppError::msg(crate::i18n::t("Bulut yedeği için Supabase'te supabase/cloud_backup.sql dosyası henüz çalıştırılmamış."));
    }
    e
}

async fn upsert_row(state: &AppState, row: Value) -> Result<()> {
    crate::cloud::api(
        &state.http,
        &state.paths.root,
        "POST",
        "/rest/v1/cloud_backups",
        &[("on_conflict".into(), "owner,path".into())],
        Some(row),
        Some("resolution=merge-duplicates,return=minimal"),
    )
    .await
    .map(|_| ())
    .map_err(friendly)
}

/// Bir klasördeki dosyaları zip'e ekle (`prefix/göreli yol` adıyla)
fn add_dir<W: Write + std::io::Seek>(zw: &mut zip::ZipWriter<W>, src: &Path, prefix: &str, skip: &dyn Fn(&Path) -> bool) -> Result<u64> {
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut total = 0;
    for e in walkdir::WalkDir::new(src).into_iter().flatten() {
        let rel = e.path().strip_prefix(src).unwrap_or(e.path());
        if rel.as_os_str().is_empty() || skip(rel) {
            continue;
        }
        let name = format!("{prefix}/{}", rel.to_string_lossy().replace('\\', "/"));
        if e.file_type().is_dir() {
            zw.add_directory(name, opts)?;
        } else {
            total += e.metadata().map(|m| m.len()).unwrap_or(0);
            zw.start_file(name, opts)?;
            std::io::copy(&mut std::fs::File::open(e.path())?, zw)?;
        }
    }
    Ok(total)
}

/// Paketin ayar dosyaları (config/, options.txt, servers.dat) → zip
fn zip_configs(game: &Path) -> Result<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let mut total = 0;
        for f in ["options.txt", "servers.dat", "optionsof.txt", "optionsshaders.txt"] {
            let p = game.join(f);
            if let Ok(bytes) = std::fs::read(&p) {
                total += bytes.len() as u64;
                zw.start_file(f, opts)?;
                zw.write_all(&bytes)?;
            }
        }
        let cfg = game.join("config");
        if cfg.is_dir() {
            total += add_dir(&mut zw, &cfg, "config", &|_| false)?;
        }
        if total > CONFIG_LIMIT {
            return Err(AppError::msg(crate::i18n::t("Paketin ayar dosyaları bulut yedeği için çok büyük.")));
        }
        zw.finish()?;
    }
    Ok(buf.into_inner())
}

fn world_dir(game: &Path, folder: &str) -> Result<PathBuf> {
    if folder.is_empty() || folder.contains("..") || folder.contains('/') || folder.contains('\\') {
        return Err(AppError::msg(crate::i18n::t("Geçersiz istek")));
    }
    let p = game.join("saves").join(folder);
    if !p.join("level.dat").is_file() {
        return Err(AppError::msg(crate::i18n::t("Dünya bulunamadı.")));
    }
    Ok(p)
}

/// Dünyayı zip'e çevir; 50 MB'ı geçerse anlaşılır hata
fn zip_world(src: &Path, folder: &str) -> Result<Vec<u8>> {
    let mut buf = std::io::Cursor::new(Vec::new());
    {
        let mut zw = zip::ZipWriter::new(&mut buf);
        add_dir(&mut zw, src, folder, &|rel| rel.file_name().is_some_and(|n| n == "session.lock"))?;
        zw.finish()?;
    }
    let bytes = buf.into_inner();
    if bytes.len() as u64 > FILE_LIMIT {
        return Err(AppError::msg(crate::i18n::tf("\"{0}\" sıkıştırılınca {1} MB; bulut yedeğinde dünya başına sınır 50 MB.", &[&folder, &(bytes.len() / 1_048_576)])));
    }
    Ok(bytes)
}

fn slug(s: &str) -> String {
    let s = crate::util::slugify(s);
    if s.is_empty() { "dunya".into() } else { s }
}

/// Paketi (mod listesi, ayarlar) buluta yedekle
pub async fn backup_instance(state: &AppState, inst_id: &str) -> Result<()> {
    crate::cloud::require_user(&state.http, &state.paths.root).await?;
    let inst = InstanceManager::new(&state.paths).get(inst_id)?;
    let set = crate::invite::manifest(state, &inst);
    let man = InstanceManifest { set, memory_mb: inst.memory_mb, extra_jvm_args: inst.extra_jvm_args.clone(), resolution: inst.resolution, group: inst.group.clone() };
    let game = state.paths.instance_game_dir(inst_id);
    let zip = tokio::task::spawn_blocking(move || zip_configs(&game)).await.map_err(|e| AppError::msg(e.to_string()))??;
    let size = zip.len() as u64;
    let rel = format!("instances/{}.zip", slug(inst_id));
    let path = crate::cloud::backup_put(&state.http, &state.paths.root, &rel, zip).await?;
    upsert_row(
        state,
        json!({
            "kind": "instance", "instance_key": inst.id, "instance_name": inst.name.chars().take(64).collect::<String>(),
            "world": null, "mc": inst.mc_version, "loader": crate::packsync::loader_name(inst.loader.kind),
            "path": path, "size": size, "manifest": man, "updated_at": chrono::Utc::now().to_rfc3339(),
        }),
    )
    .await
}

/// Bir dünyayı buluta yedekle
pub async fn backup_world(state: &AppState, inst_id: &str, folder: &str) -> Result<()> {
    crate::cloud::require_user(&state.http, &state.paths.root).await?;
    let inst = InstanceManager::new(&state.paths).get(inst_id)?;
    let src = world_dir(&state.paths.instance_game_dir(inst_id), folder)?;
    let f = folder.to_string();
    let zip = tokio::task::spawn_blocking(move || zip_world(&src, &f)).await.map_err(|e| AppError::msg(e.to_string()))??;
    let size = zip.len() as u64;
    let rel = format!("worlds/{}/{}.zip", slug(inst_id), slug(folder));
    let path = crate::cloud::backup_put(&state.http, &state.paths.root, &rel, zip).await?;
    upsert_row(
        state,
        json!({
            "kind": "world", "instance_key": inst.id, "instance_name": inst.name.chars().take(64).collect::<String>(),
            "world": folder, "mc": inst.mc_version, "loader": crate::packsync::loader_name(inst.loader.kind),
            "path": path, "size": size, "manifest": null, "updated_at": chrono::Utc::now().to_rfc3339(),
        }),
    )
    .await
}

async fn rows(state: &AppState) -> Result<Vec<Value>> {
    crate::cloud::require_user(&state.http, &state.paths.root).await?;
    let v = crate::cloud::api(
        &state.http,
        &state.paths.root,
        "GET",
        "/rest/v1/cloud_backups",
        &[("select".into(), "id,kind,instance_key,instance_name,world,mc,loader,path,size,manifest,updated_at".into()), ("order".into(), "updated_at.desc".into())],
        None,
        None,
    )
    .await
    .map_err(friendly)?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub async fn list(state: &AppState) -> Result<CloudList> {
    let local: Vec<String> = InstanceManager::new(&state.paths).list().unwrap_or_default().into_iter().map(|i| i.id).collect();
    let rows = rows(state).await?;
    let items: Vec<CloudItem> = rows
        .iter()
        .map(|r| CloudItem {
            id: r["id"].as_str().unwrap_or_default().into(),
            kind: r["kind"].as_str().unwrap_or_default().into(),
            instance_key: r["instance_key"].as_str().unwrap_or_default().into(),
            instance_name: r["instance_name"].as_str().unwrap_or_default().into(),
            world: r["world"].as_str().map(str::to_string),
            mc: r["mc"].as_str().unwrap_or_default().into(),
            loader: r["loader"].as_str().unwrap_or_default().into(),
            size: r["size"].as_u64().unwrap_or(0),
            updated_at: r["updated_at"].as_str().unwrap_or_default().into(),
            local: local.iter().any(|l| Some(l.as_str()) == r["instance_key"].as_str()),
        })
        .collect();
    let used = items.iter().map(|i| i.size).sum();
    Ok(CloudList { items, used, limit: QUOTA })
}

async fn row(state: &AppState, id: &str) -> Result<Value> {
    rows(state).await?.into_iter().find(|r| r["id"].as_str() == Some(id)).ok_or_else(|| AppError::msg(crate::i18n::t("Yedek bulunamadı.")))
}

/// Zip'i hedef klasöre aç (kaçış yollarına karşı korumalı). `rename` ilk klasör adını değiştirir.
fn unzip(bytes: &[u8], dest: &Path, rename: Option<(&str, &str)>) -> Result<()> {
    let mut za = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
    for i in 0..za.len() {
        let mut f = za.by_index(i)?;
        let Some(rel) = f.enclosed_name() else { continue };
        let mut rel = rel.to_path_buf();
        if let Some((from, to)) = rename {
            if let Ok(rest) = rel.strip_prefix(from) {
                rel = Path::new(to).join(rest);
            }
        }
        let out = dest.join(&rel);
        if f.is_dir() {
            std::fs::create_dir_all(&out)?;
            continue;
        }
        if let Some(p) = out.parent() {
            std::fs::create_dir_all(p)?;
        }
        let mut data = Vec::new();
        f.read_to_end(&mut data)?;
        std::fs::write(&out, data)?;
    }
    Ok(())
}

/// Paketi geri yükle: yeni bir instance olarak kurar (modlar Modrinth'ten iner)
pub async fn restore_instance(state: &AppState, id: &str) -> Result<Instance> {
    let r = row(state, id).await?;
    if r["kind"] != "instance" {
        return Err(AppError::msg(crate::i18n::t("Geçersiz istek")));
    }
    let man: InstanceManifest = serde_json::from_value(r["manifest"].clone()).map_err(|_| AppError::msg(crate::i18n::t("Yedek okunamadı.")))?;
    let zip = crate::cloud::backup_get(&state.http, &state.paths.root, r["path"].as_str().unwrap_or_default()).await?;
    let mgr = InstanceManager::new(&state.paths);
    let mut inst = mgr.create(NewInstance {
        name: r["instance_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&man.set.n).to_string(),
        mc_version: man.set.mc.clone(),
        loader: Loader { kind: crate::packsync::loader_kind(&man.set.l), version: None },
        icon: None,
        group: man.group.clone(),
    })?;
    inst.memory_mb = man.memory_mb;
    inst.extra_jvm_args = man.extra_jvm_args.clone();
    inst.resolution = man.resolution;
    mgr.save(&inst)?;
    let game = state.paths.instance_game_dir(&inst.id);
    unzip(&zip, &game, None)?;
    if !(man.set.m.is_empty() && man.set.r.is_empty() && man.set.s.is_empty()) {
        crate::livemods::import_set(state, &inst.id, &crate::setshare::pack(&man.set)?, false).await?;
    }
    Ok(inst)
}

/// Dünyayı bir instance'a geri yükle; aynı adda dünya varsa "(bulut)" ekiyle açılır. Dünya klasörünü döner.
pub async fn restore_world(state: &AppState, id: &str, target: &str) -> Result<String> {
    let r = row(state, id).await?;
    let folder = r["world"].as_str().filter(|_| r["kind"] == "world").ok_or_else(|| AppError::msg(crate::i18n::t("Geçersiz istek")))?.to_string();
    InstanceManager::new(&state.paths).get(target)?;
    let zip = crate::cloud::backup_get(&state.http, &state.paths.root, r["path"].as_str().unwrap_or_default()).await?;
    let saves = state.paths.instance_game_dir(target).join("saves");
    std::fs::create_dir_all(&saves)?;
    let mut name = folder.clone();
    let mut n = 1;
    while saves.join(&name).exists() {
        name = if n == 1 { format!("{folder} (bulut)") } else { format!("{folder} (bulut {n})") };
        n += 1;
    }
    let (f, nm) = (folder.clone(), name.clone());
    tokio::task::spawn_blocking(move || unzip(&zip, &saves, Some((&f, &nm)))).await.map_err(|e| AppError::msg(e.to_string()))??;
    Ok(name)
}

pub async fn delete(state: &AppState, id: &str) -> Result<()> {
    let r = row(state, id).await?;
    crate::cloud::backup_delete(&state.http, &state.paths.root, r["path"].as_str().unwrap_or_default()).await?;
    crate::cloud::api(&state.http, &state.paths.root, "DELETE", "/rest/v1/cloud_backups", &[("id".into(), format!("eq.{id}"))], None, None).await.map_err(friendly)?;
    Ok(())
}

/// Oyun kapanınca: paket ve bu oturumda değişen dünyalar (sınırı aşanlar atlanır)
pub async fn auto_after_session(state: &AppState, inst_id: &str, session_secs: u64) {
    if session_secs < 60 || !state.settings.read().cloud_backup_auto || crate::cloud::current_user(&state.http, &state.paths.root).await.is_none() {
        return;
    }
    if let Err(e) = backup_instance(state, inst_id).await {
        tracing::warn!("bulut yedeği (paket) alınamadı: {e}");
        return;
    }
    let since = std::time::SystemTime::now() - std::time::Duration::from_secs(session_secs + 60);
    let Ok(rd) = std::fs::read_dir(state.paths.instance_game_dir(inst_id).join("saves")) else { return };
    for e in rd.flatten() {
        let changed = std::fs::metadata(e.path().join("level.dat")).and_then(|m| m.modified()).map(|t| t >= since).unwrap_or(false);
        if changed {
            let folder = e.file_name().to_string_lossy().to_string();
            if let Err(err) = backup_world(state, inst_id, &folder).await {
                tracing::warn!("bulut yedeği ({folder}) alınamadı: {err}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_roundtrip_with_rename() {
        let tmp = std::env::temp_dir().join(format!("west-cloud-{}", std::process::id()));
        let world = tmp.join("game/saves/Yeni Dünya");
        std::fs::create_dir_all(world.join("region")).unwrap();
        std::fs::write(world.join("level.dat"), b"lvl").unwrap();
        std::fs::write(world.join("region/r.0.0.mca"), vec![7u8; 4096]).unwrap();
        std::fs::write(world.join("session.lock"), b"x").unwrap();
        let src = world_dir(&tmp.join("game"), "Yeni Dünya").unwrap();
        let zip = zip_world(&src, "Yeni Dünya").unwrap();
        let out = tmp.join("out");
        unzip(&zip, &out, Some(("Yeni Dünya", "Yeni Dünya (bulut)"))).unwrap();
        assert_eq!(std::fs::read(out.join("Yeni Dünya (bulut)/level.dat")).unwrap(), b"lvl");
        assert_eq!(std::fs::read(out.join("Yeni Dünya (bulut)/region/r.0.0.mca")).unwrap().len(), 4096);
        assert!(!out.join("Yeni Dünya (bulut)/session.lock").exists());
        assert!(world_dir(&tmp.join("game"), "../x").is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
