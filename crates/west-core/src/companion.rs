//! West Companion oyun içi modunun launcher tarafı:
//! - uyumlu instance'lara (26.3 / 26.2 / 1.21.11 Fabric, 1.21.1 Fabric/NeoForge) doğru sürümü kurar, uyumsuzlardan kaldırır
//! - Fabric'te gerekli Fabric API'yi yoksa kurar
//! - offline hesabın skinini `west/skin.png` olarak yazar
//! - `config/west-companion.json`'u launcher'dan okuyup yazar (oyun canlı okur)

use crate::content::install::{install, InstallCtx};
use crate::content::{Kind, Source};
use crate::core::http::Http;
use crate::core::ProgressFn;
use crate::error::Result;
use crate::instance::{Instance, LoaderKind};
use crate::paths::Paths;
use crate::util::write_json_atomic;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const JAR_PREFIX: &str = "west-companion";

/// Minecraft sürümü + yükleyici → paketlenmiş mod dosyası. Her sürüm ayrı derlenir.
pub fn jar_name(mc: &str, kind: LoaderKind) -> Option<&'static str> {
    Some(match (kind, mc) {
        (LoaderKind::Fabric, "26.3") => "west-companion-fabric-26.3.jar",
        (LoaderKind::Fabric, "26.2") => "west-companion-fabric-26.2.jar",
        (LoaderKind::Fabric, "1.21.11") => "west-companion-fabric-1.21.11.jar",
        (LoaderKind::Fabric, "1.21.1") => "west-companion-fabric.jar",
        (LoaderKind::NeoForge, "1.21.1") => "west-companion-neoforge.jar",
        _ => return None,
    })
}

pub fn bundled_jar(resource_dir: &Path, inst: &Instance) -> Option<PathBuf> {
    let name = jar_name(&inst.mc_version, inst.loader.kind)?;
    [resource_dir.join("companion").join(name), resource_dir.join("resources/companion").join(name)].into_iter().find(|p| p.exists())
}

pub fn compatible(inst: &Instance) -> bool {
    jar_name(&inst.mc_version, inst.loader.kind).is_some()
}

fn installed_jars(mods: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(mods)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with(JAR_PREFIX)).unwrap_or(false)).collect())
        .unwrap_or_default()
}

pub fn remove(game_dir: &Path) {
    for j in installed_jars(&game_dir.join("mods")) {
        let _ = std::fs::remove_file(j);
    }
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrepareReport {
    pub installed: bool,
    pub notes: Vec<String>,
}

/// Oyun başlamadan hemen önce çağrılır. Hata olursa oyun yine açılır (mod opsiyoneldir).
pub async fn prepare(http: &Http, paths: &Paths, resource_dir: &Path, inst: &Instance, enabled: bool, progress: ProgressFn) -> PrepareReport {
    let game = paths.instance_game_dir(&inst.id);
    let mods = game.join("mods");
    let mut rep = PrepareReport::default();
    let Some(src) = bundled_jar(resource_dir, inst).filter(|_| enabled && compatible(inst)) else {
        remove(&game);
        return rep;
    };
    let target = mods.join(format!("{JAR_PREFIX}.jar"));
    // İçerik aynı mı (yalnızca boyuta bakmak yetmez: yeni sürüm tesadüfen aynı boyutta olabilir)
    let same = match (std::fs::read(&target), std::fs::read(&src)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    };
    if !same {
        remove(&game);
        if let Err(e) = std::fs::create_dir_all(&mods).and_then(|_| std::fs::copy(&src, &target)) {
            rep.notes.push(crate::i18n::tf("West Companion kurulamadı: {0}", &[&e]));
            return rep;
        }
    }
    rep.installed = true;

    if inst.loader.kind == LoaderKind::Fabric {
        // Önce dosya adına bak (anında); yalnızca bulunamazsa bütün jar'ları açıp tara
        let by_name = std::fs::read_dir(&mods)
            .map(|rd| rd.flatten().any(|e| {
                let n = e.file_name().to_string_lossy().to_lowercase();
                n.starts_with("fabric-api") && n.ends_with(".jar")
            }))
            .unwrap_or(false);
        let has_api = by_name || crate::crash::modinfo::scan(&mods).unwrap_or_default().iter().any(|m| m.provides.contains("fabric-api"));
        if !has_api {
            let ctx = InstallCtx {
                http,
                cf_key: None,
                instance_id: &inst.id,
                instance_dir: paths.instance_dir(&inst.id),
                game_dir: game.clone(),
                mc_version: inst.mc_version.clone(),
                loader: Some("fabric".into()),
                progress,
            };
            match install(&ctx, Source::Modrinth, "fabric-api", Kind::Mod).await {
                Ok(_) => rep.notes.push(crate::i18n::t("West Companion için Fabric API kuruldu")),
                Err(e) => {
                    // Fabric API olmadan mod yüklenemez → oyunu bozmamak için kaldır
                    remove(&game);
                    rep.installed = false;
                    rep.notes.push(crate::i18n::tf("Fabric API kurulamadığı için West Companion bu açılışta devre dışı: {0}", &[&e]));
                }
            }
        }
    }
    rep
}

/// Offline hesap skini (yoksa dosyalar silinir → mod normal skini kullanır).
pub fn write_skin(game_dir: &Path, skin: Option<(&[u8], bool)>) -> Result<()> {
    let dir = game_dir.join("west");
    match skin {
        Some((png, slim)) => {
            std::fs::create_dir_all(&dir)?;
            std::fs::write(dir.join("skin.png"), png)?;
            write_json_atomic(&dir.join("skin.json"), &serde_json::json!({ "offline": true, "slim": slim }))
        }
        None => {
            let _ = std::fs::remove_file(dir.join("skin.json"));
            let _ = std::fs::remove_file(dir.join("skin.png"));
            Ok(())
        }
    }
}

/// Modun ayar dosyası — alan adları mod tarafındaki WestConfig ile birebir aynı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct CompanionConfig {
    pub fullbright: bool,
    pub fps_overlay: bool,
}

impl Default for CompanionConfig {
    fn default() -> Self {
        Self { fullbright: false, fps_overlay: false }
    }
}

fn config_path(game_dir: &Path) -> PathBuf {
    game_dir.join("config").join("west-companion.json")
}

pub fn read_config(game_dir: &Path) -> CompanionConfig {
    std::fs::read(config_path(game_dir)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Yalnızca launcher'ın bildiği alanları değiştirir; mod tarafındaki HUD düzeni,
/// tema ve diğer ayarlar korunur.
pub fn write_config(game_dir: &Path, cfg: &CompanionConfig) -> Result<()> {
    let p = config_path(game_dir);
    let mut v: serde_json::Value = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({});
    }
    if let (Some(o), serde_json::Value::Object(patch)) = (v.as_object_mut(), serde_json::to_value(cfg)?) {
        o.extend(patch);
    }
    write_json_atomic(&p, &v)
}

/// Launcher ayarlarını (müzik, performans modu, West menüleri …) oyunun West Companion ayarına işler.
/// Yalnızca bu alanlar değişir; HUD düzeni ve oyunda yapılan diğer ayarlar korunur.
pub fn apply_prefs(game_dir: &Path, s: &crate::settings::Settings) -> Result<()> {
    let p = config_path(game_dir);
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut v: serde_json::Value = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_else(|| serde_json::json!({}));
    if !v.is_object() {
        v = serde_json::json!({});
    }
    let a = &s.accessibility;
    let o = v.as_object_mut().unwrap();
    o.insert("music".into(), s.music.into());
    o.insert("musicInGame".into(), s.music_in_game.into());
    o.insert("performanceMode".into(), a.performance_mode.into());
    o.insert("customTitle".into(), a.west_menus.into());
    o.insert("hudEnabled".into(), a.west_hud.into());
    o.insert("animations".into(), a.game_animations.into());
    o.insert("smoothFont".into(), a.smooth_font.into());
    // West shader kaldırıldı; eski ayar dosyalarında kalmasın
    o.remove("westShader");
    // Mağaza ve West Coin kaldırıldı: eski görünüm/coin alanları oyun ayarından da silinir
    for k in ["cosmetics", "owned", "coins", "plus"] {
        o.remove(k);
    }
    // Arayüz dili (oyun içi West menüleri de bunu kullanır)
    o.insert("language".into(), if s.language.is_empty() { "tr".into() } else { s.language.clone().into() });
    write_json_atomic(&p, &v)
}

/// Oyunun grafik ayarlarını hafifletir (options.txt). Var olan değerler yalnızca daha ağırsa düşürülür.

pub fn apply_low_graphics(game_dir: &Path) -> Result<()> {
    let p = game_dir.join("options.txt");
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    let mut set = |key: &str, val: &str, only_if_higher: Option<u32>| {
        let prefix = format!("{key}:");
        if let Some(l) = lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            if let Some(max) = only_if_higher {
                let cur: u32 = l[prefix.len()..].trim().parse().unwrap_or(u32::MAX);
                if cur <= max {
                    return;
                }
            }
            *l = format!("{prefix}{val}");
        } else {
            lines.push(format!("{prefix}{val}"));
        }
    };
    set("renderDistance", "8", Some(8));
    set("simulationDistance", "6", Some(6));
    set("particles", "2", None); // en az
    set("renderClouds", "\"false\"", None);
    set("entityShadows", "false", None);
    set("biomeBlendRadius", "0", None);
    set("graphicsMode", "0", None); // hızlı
    set("enableVsync", "false", None);
    set("entityDistanceScaling", "0.75", None);
    std::fs::write(&p, lines.join("\n") + "\n")?;
    Ok(())
}

/// options.txt satırları üzerinde küçük düzenleyici
struct Options {
    lines: Vec<String>,
    changed_visual: bool,
}

impl Options {
    fn get(&self, key: &str) -> Option<String> {
        let prefix = format!("{key}:");
        self.lines.iter().find(|l| l.starts_with(&prefix)).map(|l| l[prefix.len()..].trim().to_string())
    }
    fn put(&mut self, key: &str, val: &str, visual: bool) {
        let prefix = format!("{key}:");
        match self.lines.iter_mut().find(|l| l.starts_with(&prefix)) {
            Some(l) if l[prefix.len()..].trim() == val => return,
            Some(l) => *l = format!("{prefix}{val}"),
            None => self.lines.push(format!("{prefix}{val}")),
        }
        self.changed_visual |= visual;
    }
    /// Sayısal ayarı en fazla `max` yapar (daha düşükse dokunmaz). Dosyada yoksa oyunun varsayılanı
    /// `default` kabul edilir.
    fn cap(&mut self, key: &str, max: f64, default: f64) {
        let cur = self.get(key).and_then(|v| v.parse::<f64>().ok()).unwrap_or(default);
        if cur > max {
            let v = if max.fract() == 0.0 && !key.ends_with("Scaling") { format!("{}", max as i64) } else { format!("{max}") };
            self.put(key, &v, true);
        }
    }
    /// Sayısal ayarı en az `min` yapar (parçacıklarda büyük sayı = daha az)
    fn floor(&mut self, key: &str, min: i64, default: i64) {
        let cur = self.get(key).and_then(|v| v.parse::<i64>().ok()).unwrap_or(default);
        if cur < min {
            self.put(key, &min.to_string(), true);
        }
    }
}

/// Modsuz hızlandırma: oyun ayarlarını bilgisayarın sınıfına göre ayarlar. Değerler yalnızca daha ağırsa
/// düşürülür. Her pakette `rev` başına bir kez çalışır; sonra oyunda yapılan değişikliklere dokunulmaz.
/// Dönüş: bu çağrıda ayar yapıldıysa true.
pub fn apply_boost(game_dir: &Path, tier: crate::java::jvm::Tier, rev: u32) -> Result<bool> {
    use crate::java::jvm::Tier;
    let marker = game_dir.join("config").join("west-boost.json");
    let done: Option<serde_json::Value> = std::fs::read(&marker).ok().and_then(|b| serde_json::from_slice(&b).ok());
    if done.as_ref().and_then(|v| v["rev"].as_u64()) == Some(rev as u64) && done.as_ref().and_then(|v| v["tier"].as_str()) == Some(tier.slug()) {
        return Ok(false);
    }
    let p = game_dir.join("options.txt");
    let text = std::fs::read_to_string(&p).unwrap_or_default();
    let mut o = Options { lines: text.lines().map(String::from).collect(), changed_visual: false };
    let low = tier == Tier::Low;
    let mid = tier == Tier::Mid;

    // Her bilgisayarda: görüntüyü değiştirmeden takılmayı azaltanlar
    o.put("enableVsync", "false", false); // dikey eşitleme kare süresini ekran yenilemesine kilitler
    o.put("prioritizeChunkUpdates", "0", false); // parça güncellemeleri ana iş parçacığını bekletmesin
    o.put("syncChunkWrites", "false", false); // Windows'ta dünya kaydında kare donmalarının başlıca nedeni
    o.put("inactivityFpsLimit", "\"afk\"", false); // oyun arka plandayken kartı boşuna yormasın
    o.cap("menuBackgroundBlurriness", if low { 0.0 } else { 2.0 }, 5.0);

    // Mesafeler: işlemciyi en çok simülasyon mesafesi yorar
    let (render, sim) = match tier {
        Tier::Low => (8.0, 5.0),
        Tier::Mid => (12.0, 8.0),
        Tier::High => (32.0, 10.0),
    };
    o.cap("renderDistance", render, 12.0);
    o.cap("simulationDistance", sim, 12.0);
    o.cap("biomeBlendRadius", if low { 0.0 } else if mid { 1.0 } else { 2.0 }, 2.0);
    o.cap("mipmapLevels", if low { 1.0 } else { 3.0 }, 4.0);
    if low || mid {
        o.put("entityShadows", "false", true);
        o.cap("weatherRadius", if low { 5.0 } else { 8.0 }, 10.0);
        o.cap("cloudRange", if low { 32.0 } else { 48.0 }, 64.0);
        o.put("improvedTransparency", "false", true);
        // Eski sürümler: muhteşem → süslü, zayıfta hızlı
        let gm = o.get("graphicsMode").and_then(|v| v.parse::<i64>().ok()).unwrap_or(1);
        if low && gm > 0 {
            o.put("graphicsMode", "0", true);
        } else if gm > 1 {
            o.put("graphicsMode", "1", true);
        }
        if o.get("renderClouds").as_deref() == Some("\"true\"") {
            o.put("renderClouds", if low { "\"false\"" } else { "\"fast\"" }, true);
        }
    }
    if low {
        o.floor("particles", 2, 0);
        o.put("cutoutLeaves", "false", true);
        o.put("chunkSectionFadeInTime", "0.0", true);
        o.cap("entityDistanceScaling", 0.75, 1.0);
        o.put("ao", "false", true);
    } else if mid {
        o.floor("particles", 1, 0);
    }
    // Ayarlar tek tek değiştiyse grafik ön ayarı "özel" olur (26.x); yoksa oyun açılışta ön ayara döner
    if o.changed_visual && o.get("graphicsPreset").is_some() {
        o.put("graphicsPreset", "\"custom\"", false);
    }
    std::fs::write(&p, o.lines.join("\n") + "\n")?;
    if let Some(dir) = marker.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(&marker, serde_json::json!({ "rev": rev, "tier": tier.slug() }).to_string())?;
    Ok(true)
}

/// Performans modunda kurulan optimizasyon modları (Modrinth). Sürüme uymayanlar sessizce atlanır.
pub const PERF_MODS: &[&str] = &["sodium", "lithium", "ferrite-core", "entityculling", "immediatelyfast", "modernfix"];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn config_matches_mod_field_names() {
        let v = serde_json::to_value(CompanionConfig::default()).unwrap();
        for k in ["fullbright", "fpsOverlay"] {
            assert!(v.get(k).is_some(), "{k}");
        }
        // Mod'un Gson ile yazdığı biçim de okunabilmeli
        let from_mod: CompanionConfig = serde_json::from_str(r#"{"fullbright":true,"fpsOverlay":true,"menuMode":"button","pose":"wave"}"#).unwrap();
        assert!(from_mod.fullbright && from_mod.fps_overlay);
    }

    #[test]
    fn launcher_write_keeps_hud_layout() {
        let dir = std::env::temp_dir().join(format!("west-comp-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(dir.join("config/west-companion.json"), r#"{"fullbright":false,"theme":"pixel-night","elements":{"fps":{"x":0.5}}}"#).unwrap();
        write_config(&dir, &CompanionConfig { fullbright: true, fps_overlay: true }).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("config/west-companion.json")).unwrap()).unwrap();
        assert_eq!(v["fullbright"], true);
        assert_eq!(v["theme"], "pixel-night");
        assert_eq!(v["elements"]["fps"]["x"], 0.5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prefs_keep_hud_and_low_graphics_lowers_only() {
        let dir = std::env::temp_dir().join(format!("west-prefs-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("config")).unwrap();
        std::fs::write(dir.join("config/west-companion.json"), r#"{"elements":{"fps":{"x":0.5}},"music":true,"coins":2450,"owned":["cape_west"],"cosmetics":{"cape":"cape_west"},"plus":true}"#).unwrap();
        let mut s = crate::settings::Settings::default();
        s.music = false;
        s.accessibility.performance_mode = true;
        apply_prefs(&dir, &s).unwrap();
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.join("config/west-companion.json")).unwrap()).unwrap();
        assert_eq!(v["music"], false);
        assert_eq!(v["performanceMode"], true);
        assert_eq!(v["elements"]["fps"]["x"], 0.5);
        // Mağaza kaldırıldı: eski coin/görünüm alanları silinir
        for k in ["coins", "owned", "cosmetics", "plus"] {
            assert!(v.get(k).is_none(), "{k} silinmeli");
        }

        std::fs::write(dir.join("options.txt"), "renderDistance:4\nparticles:0\nfov:0.0\n").unwrap();
        apply_low_graphics(&dir).unwrap();
        let o = std::fs::read_to_string(dir.join("options.txt")).unwrap();
        assert!(o.contains("renderDistance:4"), "düşük değer korunmalı");
        assert!(o.contains("particles:2"));
        assert!(o.contains("fov:0.0"));
        assert!(o.contains("simulationDistance:6"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn boost_once_and_lowers_only() {
        use crate::java::jvm::Tier;
        let dir = std::env::temp_dir().join(format!("west-boost-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("options.txt"), "renderDistance:6\nsimulationDistance:12\nenableVsync:true\ngraphicsPreset:\"fancy\"\nrenderClouds:\"true\"\nparticles:0\nfov:0.0\n").unwrap();
        assert!(apply_boost(&dir, Tier::Mid, 1).unwrap());
        let o = std::fs::read_to_string(dir.join("options.txt")).unwrap();
        assert!(o.contains("renderDistance:6"), "düşük değer korunmalı");
        assert!(o.contains("simulationDistance:8"));
        assert!(o.contains("enableVsync:false"));
        assert!(o.contains("syncChunkWrites:false"));
        assert!(o.contains("renderClouds:\"fast\""));
        assert!(o.contains("particles:1"));
        assert!(o.contains("graphicsPreset:\"custom\""));
        assert!(o.contains("fov:0.0"));
        // Oyuncu sonra değiştirirse bir daha dokunulmaz
        std::fs::write(dir.join("options.txt"), "simulationDistance:16\n").unwrap();
        assert!(!apply_boost(&dir, Tier::Mid, 1).unwrap());
        assert!(std::fs::read_to_string(dir.join("options.txt")).unwrap().contains("simulationDistance:16"));
        // "Yeniden ayarla"
        assert!(apply_boost(&dir, Tier::Mid, 2).unwrap());
        assert!(std::fs::read_to_string(dir.join("options.txt")).unwrap().contains("simulationDistance:8"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn jars_per_version() {
        assert_eq!(jar_name("26.3", LoaderKind::Fabric), Some("west-companion-fabric-26.3.jar"));
        assert_eq!(jar_name("26.2", LoaderKind::Fabric), Some("west-companion-fabric-26.2.jar"));
        assert_eq!(jar_name("1.21.11", LoaderKind::Fabric), Some("west-companion-fabric-1.21.11.jar"));
        assert!(jar_name("26.2", LoaderKind::NeoForge).is_none());
        assert!(jar_name("1.20.1", LoaderKind::Fabric).is_none());
    }
}