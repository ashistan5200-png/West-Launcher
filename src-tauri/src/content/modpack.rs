//! Modpack kurulumu: Modrinth `.mrpack` ve CurseForge `manifest.json` paketleri
//! yeni ve tamamen izole bir instance olarak kurulur.

use super::{curseforge, modrinth, safe_rel, save_index, InstalledContent, Kind, Source};
use crate::core::http::{DownloadTask, Http};
use crate::core::{report, ProgressFn};
use crate::error::{AppError, Result};
use crate::instance::{Instance, InstanceManager, Loader, LoaderKind, NewInstance};
use crate::paths::Paths;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Read;
use std::path::Path;

pub struct PackCtx<'a> {
    pub http: &'a Http,
    pub paths: &'a Paths,
    pub cf_key: Option<&'a str>,
    pub concurrency: usize,
    pub progress: ProgressFn,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MrIndex {
    name: String,
    #[serde(default)]
    version_id: String,
    files: Vec<MrFile>,
    dependencies: HashMap<String, String>,
}

#[derive(Deserialize)]
struct MrFile {
    path: String,
    hashes: HashMap<String, String>,
    downloads: Vec<String>,
    #[serde(rename = "fileSize")]
    file_size: Option<u64>,
    env: Option<HashMap<String, String>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfManifest {
    name: String,
    #[serde(default)]
    version: String,
    minecraft: CfMinecraft,
    files: Vec<CfFileRef>,
    #[serde(default = "default_overrides")]
    overrides: String,
}
fn default_overrides() -> String {
    "overrides".into()
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfMinecraft {
    version: String,
    mod_loaders: Vec<CfLoader>,
}
#[derive(Deserialize)]
struct CfLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFileRef {
    #[serde(rename = "projectID")]
    project_id: u64,
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "yes")]
    required: bool,
}
fn yes() -> bool {
    true
}

fn read_zip_entry(zip: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<Vec<u8>> {
    let mut f = zip.by_name(name).ok()?;
    let mut b = Vec::new();
    f.read_to_end(&mut b).ok()?;
    Some(b)
}

/// Modrinth'in .mrpack biçiminde izin verdiği indirme adresleri (topluluk paketleri yalnızca bunlardan dosya çekebilir)
const MR_ALLOWED_HOSTS: &[&str] = &["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

fn allowed_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").to_ascii_lowercase();
    MR_ALLOWED_HOSTS.iter().any(|h| host == *h)
}

fn mr_loader(deps: &HashMap<String, String>) -> Loader {
    for (key, kind) in [("neoforge", LoaderKind::NeoForge), ("forge", LoaderKind::Forge), ("quilt-loader", LoaderKind::Quilt), ("fabric-loader", LoaderKind::Fabric)] {
        if let Some(v) = deps.get(key) {
            return Loader { kind, version: Some(v.clone()) };
        }
    }
    Loader { kind: LoaderKind::Vanilla, version: None }
}

fn cf_loader(loaders: &[CfLoader]) -> Loader {
    let l = loaders.iter().find(|l| l.primary).or_else(|| loaders.first());
    let Some(l) = l else { return Loader { kind: LoaderKind::Vanilla, version: None } };
    let (name, ver) = l.id.split_once('-').unwrap_or((l.id.as_str(), ""));
    let kind = match name {
        "neoforge" => LoaderKind::NeoForge,
        "forge" => LoaderKind::Forge,
        "fabric" => LoaderKind::Fabric,
        "quilt" => LoaderKind::Quilt,
        _ => LoaderKind::Vanilla,
    };
    Loader { kind, version: (!ver.is_empty()).then(|| ver.to_string()) }
}

/// Güncellemede üzerine yazılmayan, oyuncuya ait dosyalar (dünyalar, oyun ayarları, sunucu listesi)
fn protected(rel: &Path) -> bool {
    let s = rel.to_string_lossy().replace('\\', "/");
    let first = s.split('/').next().unwrap_or("");
    matches!(first, "saves" | "screenshots" | "options.txt" | "optionsof.txt" | "optionsshaders.txt" | "servers.dat" | "servers.dat_old" | crate::paths::META_DIR)
}

/// `overrides/` (ve mrpack'te `client-overrides/`) içeriğini oyun klasörüne açar; yazılan göreli yolları döndürür.
/// `keep_player` açıkken dünyalar ve oyun ayarları gibi oyuncu dosyalarına dokunulmaz.
fn extract_overrides(zip: &mut zip::ZipArchive<std::fs::File>, prefixes: &[&str], game_dir: &Path, keep_player: bool) -> Result<Vec<String>> {
    let mut written = Vec::new();
    for i in 0..zip.len() {
        let mut e = zip.by_index(i)?;
        if e.is_dir() {
            continue;
        }
        let name = e.name().to_string();
        let Some(rel) = prefixes.iter().find_map(|p| name.strip_prefix(&format!("{p}/"))) else { continue };
        let Some(rel) = safe_rel(rel) else { continue };
        if keep_player && protected(&rel) && game_dir.join(&rel).exists() {
            continue;
        }
        let dest = game_dir.join(&rel);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut out = std::fs::File::create(dest)?;
        std::io::copy(&mut e, &mut out)?;
        written.push(rel.to_string_lossy().replace('\\', "/"));
    }
    Ok(written)
}

/// Kurulu modpack'in nereden geldiği; güncelleme denetimi için `.west/modpack.json`
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackOrigin {
    pub source: Option<Source>,
    pub project_id: Option<String>,
    pub version_id: Option<String>,
    /// Paketin kendi sürüm adı (ör. "2.1")
    #[serde(default)]
    pub version_name: String,
    /// Paketin oyun klasörüne koyduğu dosyalar (göreli); güncellemede kalkanlar silinir
    #[serde(default)]
    pub files: Vec<String>,
    /// Hakkında masaüstü bildirimi gönderilen son sürüm (aynı sürüm için tekrar bildirilmez)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notified: Option<String>,
}

fn origin_file(instance_dir: &Path) -> std::path::PathBuf {
    instance_dir.join("modpack.json")
}

pub fn load_origin(instance_dir: &Path) -> Option<PackOrigin> {
    std::fs::read(origin_file(instance_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok())
}

fn save_origin(instance_dir: &Path, o: &PackOrigin) -> Result<()> {
    crate::util::write_json_atomic(&origin_file(instance_dir), o)
}

/// Paket arşivinden okunan kurulum planı
struct Plan {
    name: String,
    version_name: String,
    mc: String,
    loader: Loader,
    downloads: Vec<(String, String, Option<String>, Option<u64>)>,
    overrides: Vec<String>,
    index: Option<Vec<InstalledContent>>,
    kind: &'static str,
}

async fn plan(ctx: &PackCtx<'_>, zip: &mut zip::ZipArchive<std::fs::File>, title: &str) -> Result<Plan> {
    if let Some(bytes) = read_zip_entry(zip, "modrinth.index.json") {
        let idx: MrIndex = serde_json::from_slice(&bytes)?;
        let mc = idx.dependencies.get("minecraft").cloned().ok_or_else(|| AppError::msg(crate::i18n::t("paket MC sürümü belirtmiyor")))?;
        let mut downloads = Vec::new();
        for f in idx.files {
            if !f.downloads.first().is_some_and(|u| allowed_url(u)) {
                tracing::warn!("Modpack: izin verilmeyen adresten dosya atlandı: {}", f.path);
                continue;
            }
            if f.env.as_ref().and_then(|e| e.get("client")).map(|c| c == "unsupported").unwrap_or(false) {
                continue;
            }
            let (Some(rel), Some(url)) = (safe_rel(&f.path), f.downloads.first()) else { continue };
            downloads.push((rel.to_string_lossy().replace('\\', "/"), url.clone(), f.hashes.get("sha1").cloned(), f.file_size));
        }
        return Ok(Plan {
            name: if idx.name.is_empty() { title.to_string() } else { idx.name },
            version_name: idx.version_id,
            loader: mr_loader(&idx.dependencies),
            mc,
            downloads,
            overrides: vec!["overrides".into(), "client-overrides".into()],
            index: None,
            kind: "modrinth",
        });
    }
    if let Some(bytes) = read_zip_entry(zip, "manifest.json") {
        let key = ctx.cf_key.ok_or_else(|| AppError::msg(crate::i18n::t("Bu CurseForge paketi için API anahtarı gerekli")))?;
        let man: CfManifest = serde_json::from_slice(&bytes)?;
        let refs: Vec<&CfFileRef> = man.files.iter().filter(|f| f.required).collect();
        let file_ids: Vec<u64> = refs.iter().map(|f| f.file_id).collect();
        let mod_ids: Vec<u64> = refs.iter().map(|f| f.project_id).collect();
        let (files, mods) = tokio::try_join!(curseforge::get_files(ctx.http, key, &file_ids), curseforge::get_mods(ctx.http, key, &mod_ids))?;
        let class: HashMap<u64, Kind> = mods.iter().map(|m| (m.id, curseforge::kind_of(m.class_id))).collect();
        let kind_of = |f: &curseforge::File| class.get(&f.mod_id).copied().unwrap_or(Kind::Mod);
        let downloads = files.iter().map(|f| (format!("{}/{}", kind_of(f).folder(), f.file_name), f.url(), f.sha1(), (f.file_length > 0).then_some(f.file_length))).collect();
        // Sonraki güncellemeler için içerik dizini
        let index = files
            .iter()
            .map(|f| InstalledContent {
                source: Source::Curseforge,
                project_id: f.mod_id.to_string(),
                version_id: f.id.to_string(),
                title: f.display_name.clone(),
                file: f.file_name.clone(),
                kind: kind_of(f),
                dependency_of: None,
            })
            .collect();
        return Ok(Plan {
            name: man.name.clone(),
            version_name: man.version.clone(),
            mc: man.minecraft.version.clone(),
            loader: cf_loader(&man.minecraft.mod_loaders),
            downloads,
            overrides: vec![man.overrides.clone()],
            index: Some(index),
            kind: "curseforge",
        });
    }
    Err(AppError::msg(crate::i18n::t("Tanınmayan modpack biçimi")))
}

/// Planı oyun klasörüne uygular; pakete ait dosyaların listesini döndürür
async fn apply(ctx: &PackCtx<'_>, zip: &mut zip::ZipArchive<std::fs::File>, p: &Plan, inst_id: &str, keep_player: bool) -> Result<Vec<String>> {
    let game = ctx.paths.instance_game_dir(inst_id);
    let tasks = p.downloads.iter().map(|(rel, url, sha1, size)| DownloadTask { url: url.clone(), path: game.join(rel), sha1: sha1.clone(), size: *size }).collect();
    let pr = ctx.progress.clone();
    let t = inst_id.to_string();
    ctx.http.download_all(tasks, ctx.concurrency, move |d, n| report(&pr, &t, "files", d, n)).await?;
    let prefixes: Vec<&str> = p.overrides.iter().map(String::as_str).collect();
    let mut files: Vec<String> = p.downloads.iter().map(|d| d.0.clone()).collect();
    files.extend(extract_overrides(zip, &prefixes, &game, keep_player)?);
    if let Some(index) = &p.index {
        save_index(&ctx.paths.instance_dir(inst_id), index)?;
    }
    Ok(files)
}

/// Bir paket sürümü: indirme adresi ve kimliği
struct Release {
    version_id: String,
    name: String,
    url: String,
    sha1: Option<String>,
    size: Option<u64>,
}

async fn latest_release(ctx: &PackCtx<'_>, source: Source, project_id: &str) -> Result<(String, Release)> {
    match source {
        Source::Modrinth => {
            let p = modrinth::project(ctx.http, project_id).await?;
            let versions: Vec<modrinth::Version> = ctx.http.json(&format!("{}/project/{}/version", modrinth::API, p.id)).await?;
            let v = versions.iter().find(|v| v.version_type == "release").or_else(|| versions.first()).ok_or_else(|| AppError::NotFound(crate::i18n::t("modpack sürümü").into()))?;
            let f = v.primary_file().ok_or_else(|| AppError::NotFound(crate::i18n::t("mrpack dosyası").into()))?;
            Ok((p.title, Release { version_id: v.id.clone(), name: v.version_number.clone(), url: f.url.clone(), sha1: f.hashes.get("sha1").cloned(), size: Some(f.size) }))
        }
        Source::Curseforge => {
            let key = ctx.cf_key.ok_or_else(|| AppError::msg(crate::i18n::t("CurseForge için API anahtarı gerekli")))?;
            let id: u64 = project_id.parse().map_err(|_| AppError::msg(crate::i18n::t("geçersiz kimlik")))?;
            let m = curseforge::get_mod(ctx.http, key, id).await?;
            let (files, _) = cf_latest_files(ctx.http, key, id).await?;
            let f = files.into_iter().next().ok_or_else(|| AppError::NotFound(crate::i18n::t("modpack dosyası").into()))?;
            Ok((m.name, Release { version_id: f.id.to_string(), name: f.display_name.clone(), url: f.url(), sha1: f.sha1(), size: None }))
        }
    }
}

/// Modpack'i bulur, indirir ve kurulu instance'ı döndürür.
pub async fn install(ctx: &PackCtx<'_>, source: Source, project_id: &str) -> Result<Instance> {
    let task = format!("pack-{project_id}");
    report(&ctx.progress, &task, "manifest", 0, 1);
    let archive = ctx.paths.cache().join(format!("{task}.zip"));
    let (title, rel) = latest_release(ctx, source, project_id).await?;
    ctx.http.download(&DownloadTask { url: rel.url.clone(), path: archive.clone(), sha1: rel.sha1.clone(), size: rel.size }).await?;
    let inst = install_archive(ctx, &archive, &title, &task).await?;
    let dir = ctx.paths.instance_dir(&inst.id);
    let mut o = load_origin(&dir).unwrap_or_default();
    o.source = Some(source);
    o.project_id = Some(project_id.to_string());
    o.version_id = Some(rel.version_id);
    if o.version_name.is_empty() {
        o.version_name = rel.name;
    }
    save_origin(&dir, &o)?;
    Ok(inst)
}

/// Yerel .mrpack Modrinth'te yayımlanmışsa (dosya özetiyle bulunur) kaynağını kaydet: güncellemeler gelebilsin
pub async fn link_local(ctx: &PackCtx<'_>, inst_id: &str, sha1: &str) {
    let Ok(v) = ctx.http.json::<modrinth::Version>(&format!("{}/version_file/{sha1}?algorithm=sha1", modrinth::API)).await else { return };
    let dir = ctx.paths.instance_dir(inst_id);
    let mut o = load_origin(&dir).unwrap_or_default();
    o.source = Some(Source::Modrinth);
    o.project_id = Some(v.project_id);
    o.version_id = Some(v.id);
    let _ = save_origin(&dir, &o);
}

/// İndirilen paket dosyasından (.mrpack ya da CurseForge zip) yeni instance kurar; paket dosyası sonra silinir.
/// .mrpack içindeki dosyalar yalnızca Modrinth'in izin verdiği adreslerden indirilir.
pub async fn install_archive(ctx: &PackCtx<'_>, archive: &Path, title: &str, task: &str) -> Result<Instance> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive)?)?;
    let mgr = InstanceManager::new(ctx.paths);
    let p = plan(ctx, &mut zip, title).await?;
    let mut inst = mgr.create(NewInstance { name: p.name.clone(), mc_version: p.mc.clone(), loader: p.loader.clone(), icon: None, group: Some("Modpack".into()) })?;
    let files = apply(ctx, &mut zip, &p, &inst.id, false).await?;
    inst.imported_from = Some(p.kind.into());
    save_origin(&ctx.paths.instance_dir(&inst.id), &PackOrigin { version_name: p.version_name.clone(), files, ..Default::default() })?;
    let _ = std::fs::remove_file(archive);
    mgr.save(&inst)?;
    report(&ctx.progress, task, "done", 1, 1);
    Ok(inst)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackUpdate {
    pub current: String,
    pub latest: String,
    pub available: bool,
    #[serde(skip)]
    pub latest_id: String,
    #[serde(skip)]
    pub notified: bool,
}

/// Bu sürüm için bildirim gönderildi olarak işaretle
pub fn mark_notified(instance_dir: &Path, version_id: &str) {
    if let Some(mut o) = load_origin(instance_dir) {
        o.notified = Some(version_id.to_string());
        let _ = save_origin(instance_dir, &o);
    }
}

/// Paketin yeni sürümü var mı? Kaynağı bilinmeyen paketler için `None`.
pub async fn check_update(ctx: &PackCtx<'_>, inst_id: &str) -> Result<Option<PackUpdate>> {
    let Some(o) = load_origin(&ctx.paths.instance_dir(inst_id)) else { return Ok(None) };
    let (Some(source), Some(pid)) = (o.source, o.project_id.as_deref()) else { return Ok(None) };
    let (_, rel) = latest_release(ctx, source, pid).await?;
    let available = o.version_id.as_deref() != Some(rel.version_id.as_str());
    let notified = o.notified.as_deref() == Some(rel.version_id.as_str());
    Ok(Some(PackUpdate { current: o.version_name, latest: rel.name, available, latest_id: rel.version_id, notified }))
}

/// Paketi son sürüme günceller. Dünyalar, oyun ayarları ve sunucu listesi korunur; oyuncunun sonradan eklediği
/// modlara dokunulmaz. Önce geri dönüş noktası alınır.
pub async fn update(ctx: &PackCtx<'_>, inst_id: &str) -> Result<Instance> {
    let dir = ctx.paths.instance_dir(inst_id);
    let game = ctx.paths.instance_game_dir(inst_id);
    let old = load_origin(&dir).ok_or_else(|| AppError::msg(crate::i18n::t("Bu paketin kaynağı bilinmiyor; güncellenemez")))?;
    let (Some(source), Some(pid)) = (old.source, old.project_id.clone()) else { return Err(AppError::msg(crate::i18n::t("Bu paketin kaynağı bilinmiyor; güncellenemez"))) };
    let task = inst_id.to_string();
    report(&ctx.progress, &task, "manifest", 0, 1);
    let (_, rel) = latest_release(ctx, source, &pid).await?;
    let archive = ctx.paths.cache().join(format!("pack-update-{inst_id}.zip"));
    ctx.http.download(&DownloadTask { url: rel.url.clone(), path: archive.clone(), sha1: rel.sha1.clone(), size: rel.size }).await?;
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&archive)?)?;
    let p = plan(ctx, &mut zip, "").await?;
    let _ = crate::restorepoints::create(&dir, &game, &crate::i18n::t("Modpack güncellemesinden önce"));
    // Yeni sürümde olmayan paket dosyalarını kaldır (oyuncu dosyaları hariç)
    let new: std::collections::HashSet<&str> = p.downloads.iter().map(|d| d.0.as_str()).collect();
    for f in &old.files {
        let Some(rel) = safe_rel(f) else { continue };
        if new.contains(f.as_str()) || protected(&rel) {
            continue;
        }
        let path = game.join(&rel);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_file_name(format!("{}.disabled", rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default())));
    }
    let files = apply(ctx, &mut zip, &p, inst_id, true).await?;
    drop(zip);
    let _ = std::fs::remove_file(&archive);
    let mgr = InstanceManager::new(ctx.paths);
    let mut inst = mgr.get(inst_id)?;
    inst.mc_version = p.mc.clone();
    inst.loader = p.loader.clone();
    mgr.save(&inst)?;
    save_origin(&dir, &PackOrigin { source: Some(source), project_id: Some(pid), version_id: Some(rel.version_id), version_name: if p.version_name.is_empty() { rel.name } else { p.version_name.clone() }, files, notified: None })?;
    report(&ctx.progress, &task, "done", 1, 1);
    Ok(inst)
}

async fn cf_latest_files(http: &Http, key: &str, mod_id: u64) -> Result<(Vec<curseforge::File>, ())> {
    #[derive(Deserialize)]
    struct Env {
        data: Vec<curseforge::File>,
    }
    let env: Env = http
        .client
        .get(format!("{}/mods/{mod_id}/files", curseforge::API))
        .header("x-api-key", key)
        .query(&[("pageSize", "20")])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    let mut files = env.data;
    files.sort_by_key(|f| std::cmp::Reverse((f.release_type == 1, f.id)));
    Ok((files, ()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn allowed_hosts() {
        assert!(allowed_url("https://cdn.modrinth.com/data/AANobbMI/versions/x/sodium.jar"));
        assert!(allowed_url("https://github.com/a/b/releases/download/v1/m.jar"));
        assert!(!allowed_url("http://cdn.modrinth.com/x.jar"));
        assert!(!allowed_url("https://cdn.modrinth.com.evil.site/x.jar"));
        assert!(!allowed_url("https://evil.site/cdn.modrinth.com/x.jar"));
    }

    #[test]
    fn player_files_are_protected() {
        assert!(protected(Path::new("saves/Dünya/level.dat")));
        assert!(protected(Path::new("options.txt")));
        assert!(protected(Path::new("servers.dat")));
        assert!(!protected(Path::new("config/sodium.json")));
        assert!(!protected(Path::new("mods/a.jar")));
    }

    /// Depo'dan gelen yerel .mrpack yeni bir instance olarak kurulur; izin verilmeyen adresler atlanır
    #[tokio::test]
    async fn installs_local_mrpack_as_instance() {
        let root = std::env::temp_dir().join(format!("west-pack-test-{}", uuid::Uuid::new_v4()));
        let paths = Paths::new(root.clone());
        paths.ensure().unwrap();
        let pack = root.join("macera.mrpack");
        {
            let mut w = zip::ZipWriter::new(std::fs::File::create(&pack).unwrap());
            let opt = zip::write::SimpleFileOptions::default();
            w.start_file("modrinth.index.json", opt).unwrap();
            w.write_all(br#"{"formatVersion":1,"game":"minecraft","versionId":"2.1","name":"Macera","files":[
                {"path":"mods/kotu.jar","hashes":{"sha1":"0000000000000000000000000000000000000000"},"downloads":["https://evil.site/kotu.jar"],"fileSize":10}],
                "dependencies":{"minecraft":"1.21.11","fabric-loader":"0.17.0"}}"#).unwrap();
            w.start_file("overrides/config/ayar.txt", opt).unwrap();
            w.write_all(b"merhaba").unwrap();
            w.start_file("overrides/../../kacak.txt", opt).unwrap();
            w.write_all(b"!").unwrap();
            w.finish().unwrap();
        }
        let http = Http::new();
        let ctx = PackCtx { http: &http, paths: &paths, cf_key: None, concurrency: 2, progress: crate::core::noop_progress() };
        let inst = install_archive(&ctx, &pack, "Yedek ad", "t").await.unwrap();
        assert_eq!(inst.name, "Macera");
        assert_eq!(inst.mc_version, "1.21.11");
        assert_eq!(inst.loader.kind, LoaderKind::Fabric);
        let game = paths.instance_game_dir(&inst.id);
        assert_eq!(std::fs::read_to_string(game.join("config/ayar.txt")).unwrap(), "merhaba");
        assert!(!game.join("mods/kotu.jar").exists(), "izin verilmeyen adresten dosya indirilmemeli");
        assert!(!root.join("kacak.txt").exists() && !paths.instances().join("kacak.txt").exists());
        assert!(!pack.exists(), "paket dosyası kurulumdan sonra silinir");
        let o = load_origin(&paths.instance_dir(&inst.id)).unwrap();
        assert_eq!(o.version_name, "2.1");
        assert!(o.files.contains(&"config/ayar.txt".to_string()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
