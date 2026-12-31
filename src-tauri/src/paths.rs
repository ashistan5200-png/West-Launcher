use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Yeni düzende launcher'ın paket dosyaları (instance.json, yedek dizini, natives…) oyun klasörünün içindeki
/// bu alt klasörde durur: `instances/Hayatta Kalma 26.2/.west/`. Oyun dosyaları doğrudan paket klasöründe.
pub const META_DIR: &str = ".west";

// Veri klasörünün düzeni (WestLauncher/)
pub const DIR_PACKS: &str = "Paketler";
pub const DIR_SKINS: &str = "Skinler";
pub const DIR_BACKUPS: &str = "Yedekler";
pub const DIR_JAVA: &str = "Java";
pub const DIR_GAME: &str = "Oyun";
pub const DIR_CACHE: &str = "Onbellek";
pub const DIR_CONFIG: &str = "Ayarlar";
pub const DIR_TRASH: &str = "Çöp Kutusu";

/// Ayar dosyalarının klasörü
pub fn config_dir(root: &Path) -> PathBuf {
    root.join(DIR_CONFIG)
}

/// Eski (İngilizce adlı) klasörler → yeni adlar
const RENAMES: [(&str, &str); 6] = [("instances", DIR_PACKS), ("skins", DIR_SKINS), ("backups", DIR_BACKUPS), ("java", DIR_JAVA), ("meta", DIR_GAME), ("cache", DIR_CACHE)];
/// Kökteki ayar dosyaları `Ayarlar/` altına taşınır
const CONFIG_FILES: [&str; 5] = ["settings.json", "accounts.json", "secrets.json", "west-account.json", "playlog.json"];
/// Kaldırılan özelliklerden kalan dosyalar
const LEFTOVERS: [&str; 2] = ["wallet.json", "wallet-cache.json"];

/// Veri klasörünü yeni düzene geçirir. `Paths::new`'den önce çağrılır; yarıda kesilirse sonraki açılışta sürer.
/// Hiçbir kullanıcı verisi silinmez: yalnızca kaldırılan özelliklerin dosyaları ve geçici klasör gider.
pub fn migrate_root(root: &Path) {
    if !root.is_dir() {
        return;
    }
    let names: Vec<String> = std::fs::read_dir(root).map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect()).unwrap_or_default();
    let mut moved: Vec<(PathBuf, PathBuf)> = Vec::new();
    for (old, new) in RENAMES {
        let staging = root.join(format!(".tasiniyor-{new}"));
        let (o, n) = (root.join(old), root.join(new));
        // Yalnızca tam bu adla duran eski klasör taşınır (Windows'ta "java" ile "Java" aynı klasördür)
        if names.iter().any(|x| x == old) && !names.iter().any(|x| x == new) {
            if let Err(e) = std::fs::rename(&o, &staging) {
                tracing::warn!("{old} taşınamadı: {e}");
                continue;
            }
        }
        if staging.is_dir() && !names.iter().any(|x| x == new) {
            match std::fs::rename(&staging, &n) {
                Ok(()) => moved.push((o, n)),
                Err(e) => tracing::warn!("{new} adı verilemedi: {e}"),
            }
        }
    }
    let cfg = config_dir(root);
    let _ = std::fs::create_dir_all(&cfg);
    for f in CONFIG_FILES {
        let (o, n) = (root.join(f), cfg.join(f));
        if o.is_file() && !n.exists() {
            if let Err(e) = std::fs::rename(&o, &n) {
                tracing::warn!("{f} taşınamadı: {e}");
            }
        }
    }
    for f in LEFTOVERS {
        let _ = std::fs::remove_file(root.join(f));
    }
    let _ = std::fs::remove_dir_all(root.join("tmp"));
    if !moved.is_empty() {
        rebase_stored_paths(root, &moved);
    }
}

/// Eski klasör yollarını tutan alanları (paket simgesi, kapak, Java yolu, yedek klasörü) yeni yollara çevirir
fn rebase_stored_paths(root: &Path, moved: &[(PathBuf, PathBuf)]) {
    let rebase = |v: &mut serde_json::Value, key: &str| -> bool {
        let Some(s) = v.get(key).and_then(|x| x.as_str()) else { return false };
        let p = PathBuf::from(s);
        for (o, n) in moved {
            if let Ok(rest) = p.strip_prefix(o) {
                v[key] = serde_json::Value::String(n.join(rest).to_string_lossy().to_string());
                return true;
            }
        }
        false
    };
    let fix = |file: &Path, keys: &[&str]| {
        let Ok(b) = std::fs::read(file) else { return };
        let Ok(mut v) = serde_json::from_slice::<serde_json::Value>(&b) else { return };
        let mut changed = false;
        for k in keys {
            changed |= rebase(&mut v, k);
        }
        if changed {
            if let Ok(out) = serde_json::to_vec_pretty(&v) {
                let _ = std::fs::write(file, out);
            }
        }
    };
    if let Ok(rd) = std::fs::read_dir(root.join(DIR_PACKS)) {
        for e in rd.flatten() {
            for f in [e.path().join(META_DIR).join("instance.json"), e.path().join("instance.json")] {
                fix(&f, &["icon", "banner", "javaPath"]);
            }
        }
    }
    fix(&config_dir(root).join("settings.json"), &["backupDir"]);
}

/// Launcher veri düzeni. `meta/` klasörü bilinçli olarak `.minecraft` ile aynı
/// yapıdadır (versions/, libraries/, assets/) — böylece Forge/NeoForge
/// kurulumcuları doğrudan buraya kurulum yapabilir ve tüm instance'lar
/// kütüphaneleri paylaşır (disk tasarrufu), oyun dizinleri ise tamamen izoledir.
#[derive(Debug, Clone)]
pub struct Paths {
    pub root: PathBuf,
    /// Paket kimliği → paket klasörü (yeni düzen). Burada olmayan paketler eski düzende sayılır:
    /// `instances/<kimlik>/instance.json` + `instances/<kimlik>/minecraft/`.
    folders: Arc<RwLock<HashMap<String, PathBuf>>>,
}

impl Paths {
    pub fn new(root: PathBuf) -> Self {
        let p = Self { root, folders: Default::default() };
        p.index_instances();
        p
    }

    /// Veri klasörü; taşıma işleri süreç başına bir kez yapılır (sık çağrılabilir)
    pub fn default_root() -> PathBuf {
        static ROOT: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        ROOT.get_or_init(Self::resolve_root).clone()
    }

    fn resolve_root() -> PathBuf {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        let root = base.join("WestLauncher");
        // Eski "ShardLauncher" geliştirme verisini bir kereliğine taşı
        let legacy = base.join("ShardLauncher");
        if !root.exists() && legacy.exists() {
            let _ = std::fs::rename(&legacy, &root);
        }
        migrate_root(&root);
        root
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for d in [
            self.config(),
            self.instances(),
            self.versions(),
            self.libraries(),
            self.assets().join("indexes"),
            self.assets().join("objects"),
            self.java_runtimes(),
            self.backups(),
            self.cache(),
        ] {
            std::fs::create_dir_all(d)?;
        }
        Ok(())
    }

    /// Bütün paketlerin paylaştığı oyun dosyaları (versions/, libraries/, assets/). Forge kurucusu bu yolu
    /// Java'ya argüman olarak aldığı için ad yalnızca ASCII harflerden oluşur.
    pub fn meta(&self) -> PathBuf { self.root.join(DIR_GAME) }
    pub fn versions(&self) -> PathBuf { self.meta().join("versions") }
    pub fn libraries(&self) -> PathBuf { self.meta().join("libraries") }
    pub fn assets(&self) -> PathBuf { self.meta().join("assets") }
    pub fn instances(&self) -> PathBuf { self.root.join(DIR_PACKS) }
    pub fn java_runtimes(&self) -> PathBuf { self.root.join(DIR_JAVA) }
    pub fn backups(&self) -> PathBuf { self.root.join(DIR_BACKUPS) }
    /// Silinen paketler 30 gün burada bekler
    pub fn trash(&self) -> PathBuf { self.root.join(DIR_TRASH) }
    /// İndirilen geçici dosyalar; silinse de bir şey kaybolmaz. Kurucular buradan çalıştığı için ASCII.
    pub fn cache(&self) -> PathBuf { self.root.join(DIR_CACHE) }
    pub fn tmp(&self) -> PathBuf { self.cache().join("tmp") }
    /// Ayar dosyaları (settings, hesaplar, parola, West hesabı, oyun süresi)
    pub fn config(&self) -> PathBuf { config_dir(&self.root) }
    pub fn settings_file(&self) -> PathBuf { self.config().join("settings.json") }
    pub fn accounts_file(&self) -> PathBuf { self.config().join("accounts.json") }

    pub fn version_json(&self, id: &str) -> PathBuf {
        self.versions().join(id).join(format!("{id}.json"))
    }
    pub fn version_jar(&self, id: &str) -> PathBuf {
        self.versions().join(id).join(format!("{id}.jar"))
    }
    /// Paketin bütün dosyalarını içeren klasör (silme/taşıma için)
    pub fn instance_root(&self, id: &str) -> PathBuf {
        self.folders.read().get(id).cloned().unwrap_or_else(|| self.instances().join(id))
    }
    /// Launcher'ın paket dosyaları (instance.json, içerik dizini, yedekler…)
    pub fn instance_dir(&self, id: &str) -> PathBuf {
        match self.folders.read().get(id) {
            Some(f) => f.join(META_DIR),
            None => self.instances().join(id),
        }
    }
    /// Oyunun çalıştığı klasör (mods, saves, options.txt…)
    pub fn instance_game_dir(&self, id: &str) -> PathBuf {
        match self.folders.read().get(id) {
            Some(f) => f.clone(),
            None => self.instances().join(id).join("minecraft"),
        }
    }
    pub fn instance_natives(&self, id: &str) -> PathBuf { self.instance_dir(id).join("natives") }

    /// Bu kimlik kullanımda mı (yeni ya da eski düzende)
    pub fn instance_id_taken(&self, id: &str) -> bool {
        self.folders.read().contains_key(id) || self.instances().join(id).exists()
    }

    /// Yeni düzendeki paketleri tarar: `instances/*/.west/instance.json`
    pub fn index_instances(&self) {
        let mut map = HashMap::new();
        if let Ok(rd) = std::fs::read_dir(self.instances()) {
            for e in rd.flatten() {
                let dir = e.path();
                if e.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                if let Some(id) = read_id(&dir.join(META_DIR).join("instance.json")) {
                    map.insert(id, dir);
                }
            }
        }
        *self.folders.write() = map;
    }

    pub fn register_folder(&self, id: &str, folder: PathBuf) {
        self.folders.write().insert(id.to_string(), folder);
    }
    pub fn unregister_folder(&self, id: &str) {
        self.folders.write().remove(id);
    }

    /// Paket adından boş bir klasör yolu: "Hayatta Kalma 26.2", çakışırsa "Hayatta Kalma 26.2 (2)"
    pub fn free_folder(&self, name: &str) -> PathBuf {
        let base = folder_name(name);
        let mut p = self.instances().join(&base);
        let mut n = 2;
        while p.exists() {
            p = self.instances().join(format!("{base} ({n})"));
            n += 1;
        }
        p
    }
}

fn read_id(meta: &Path) -> Option<String> {
    let b = std::fs::read(meta).ok()?;
    let v: serde_json::Value = serde_json::from_slice(&b).ok()?;
    v.get("id")?.as_str().map(String::from)
}

/// Paket adını her işletim sisteminde geçerli bir klasör adına çevirir; Türkçe harfler ve boşluklar kalır.
pub fn folder_name(name: &str) -> String {
    let cleaned: String = name.chars().map(|c| if c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') { ' ' } else { c }).collect();
    let mut s = cleaned.split_whitespace().collect::<Vec<_>>().join(" ");
    s = s.trim_end_matches(['.', ' ']).trim_start_matches('.').trim().to_string();
    if s.chars().count() > 60 {
        s = s.chars().take(60).collect::<String>().trim_end_matches(['.', ' ']).to_string();
    }
    let upper = s.to_ascii_uppercase();
    let stem = upper.split('.').next().unwrap_or("");
    let reserved = matches!(stem, "CON" | "PRN" | "AUX" | "NUL") || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    if s.is_empty() {
        "Paket".into()
    } else if reserved {
        format!("{s} paketi")
    } else {
        s
    }
}

/// Eski düzendeki paketleri (instances/<kimlik>/instance.json + minecraft/) yeni düzene taşır:
/// instances/<Paket adı>/ oyun klasörü, launcher dosyaları .west/ içinde. Kimlikler değişmez.
/// Yarıda kalan taşıma bir sonraki açılışta tamamlanır; taşınamayan paket eski düzende çalışmaya devam eder.
pub fn migrate_layout(paths: &Paths) {
    let Ok(rd) = std::fs::read_dir(paths.instances()) else { return };
    let entries: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    for dir in entries {
        let name = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let res = if name.starts_with(".migrating-") {
            finish_migration(paths, &dir)
        } else if !name.starts_with('.') && dir.join("instance.json").is_file() {
            migrate_one(paths, &dir)
        } else {
            Ok(())
        };
        if let Err(e) = res {
            tracing::warn!("paket klasörü taşınamadı ({}): {e}", dir.display());
        }
    }
    paths.index_instances();
}

fn migrate_one(paths: &Paths, dir: &Path) -> std::io::Result<()> {
    let b = std::fs::read(dir.join("instance.json"))?;
    let v: serde_json::Value = serde_json::from_slice(&b).map_err(std::io::Error::other)?;
    let id = v.get("id").and_then(|x| x.as_str()).ok_or_else(|| std::io::Error::other("kimlik yok"))?;
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(id);
    let tmp = paths.instances().join(format!(".migrating-{id}"));
    std::fs::rename(dir, &tmp)?;
    // Hedef ad, eski klasör adı serbest kaldıktan sonra seçilir (büyük/küçük harf farkı olan sistemler için)
    let target = paths.free_folder(name);
    if let Err(e) = std::fs::write(tmp.join(".target"), target.to_string_lossy().as_bytes()) {
        let _ = std::fs::rename(&tmp, dir);
        return Err(e);
    }
    finish_migration(paths, &tmp)
}

fn finish_migration(paths: &Paths, tmp: &Path) -> std::io::Result<()> {
    let target = match std::fs::read_to_string(tmp.join(".target")) {
        Ok(t) if !t.trim().is_empty() => PathBuf::from(t.trim()),
        _ => {
            // Hedef yazılmadan kesilmiş: eski adına geri koy
            let id = tmp.file_name().unwrap().to_string_lossy().trim_start_matches(".migrating-").to_string();
            return std::fs::rename(tmp, paths.instances().join(id));
        }
    };
    // Veri klasörü yeniden adlandırıldıysa hedef eski "instances" yolunu gösterir: yalnızca son ad alınır
    let target = if target.starts_with(paths.instances()) {
        target
    } else {
        match target.file_name() {
            Some(n) if target.parent().and_then(|p| p.file_name()).is_some_and(|p| p == "instances") => paths.instances().join(n),
            _ => return Err(std::io::Error::other("geçersiz hedef")),
        }
    };
    let game = tmp.join("minecraft");
    if game.is_dir() {
        std::fs::rename(&game, &target)?;
    } else {
        std::fs::create_dir_all(&target)?;
    }
    let meta = target.join(META_DIR);
    std::fs::create_dir_all(&meta)?;
    for e in std::fs::read_dir(tmp)?.flatten() {
        let n = e.file_name();
        if n == ".target" {
            continue;
        }
        std::fs::rename(e.path(), meta.join(&n))?;
    }
    let _ = std::fs::remove_file(tmp.join(".target"));
    std::fs::remove_dir(tmp)
}

/// Maven koordinatını (`group:artifact:version[:classifier][@ext]`) göreli yola çevirir.
pub fn maven_path(name: &str) -> Option<PathBuf> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let (group, artifact, version) = (parts[0], parts[1], parts[2]);
    let file = match parts.get(3) {
        Some(cls) => format!("{artifact}-{version}-{cls}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    let mut p = PathBuf::new();
    for g in group.split('.') {
        p.push(g);
    }
    p.push(artifact);
    p.push(version);
    p.push(file);
    Some(p)
}

pub fn path_to_url_segment(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_valid_everywhere() {
        assert_eq!(folder_name("Hayatta Kalma 26.2"), "Hayatta Kalma 26.2");
        assert_eq!(folder_name("  PvP: Hafif / v2?  "), "PvP Hafif v2");
        assert_eq!(folder_name("con"), "con paketi");
        assert_eq!(folder_name("..."), "Paket");
        assert_eq!(folder_name("Şeker Çiftliği."), "Şeker Çiftliği");
    }

    #[test]
    fn migrates_old_layout_and_keeps_ids() {
        let root = std::env::temp_dir().join(format!("west-paths-{}", uuid::Uuid::new_v4()));
        let old = root.join(DIR_PACKS).join("hayatta-kalma");
        std::fs::create_dir_all(old.join("minecraft").join("saves").join("Dünya")).unwrap();
        std::fs::write(old.join("instance.json"), r#"{"id":"hayatta-kalma","name":"Hayatta Kalma"}"#).unwrap();
        std::fs::write(old.join("content.json"), "[]").unwrap();
        std::fs::write(old.join("minecraft").join("options.txt"), "fov:0").unwrap();
        // Ad ile aynı klasör adına sahip başka bir paket (çakışma)
        std::fs::create_dir_all(root.join(DIR_PACKS).join("Hayatta Kalma")).unwrap();
        let p = Paths::new(root.clone());
        migrate_layout(&p);
        let game = p.instance_game_dir("hayatta-kalma");
        assert_eq!(game, root.join(DIR_PACKS).join("Hayatta Kalma (2)"));
        assert!(game.join("options.txt").exists());
        assert!(game.join("saves").join("Dünya").is_dir());
        assert!(p.instance_dir("hayatta-kalma").join("instance.json").exists());
        assert!(p.instance_dir("hayatta-kalma").join("content.json").exists());
        assert!(!old.exists());
        // Yeniden açılış: aynı düzen bulunur, bir şey taşınmaz
        let p2 = Paths::new(root.clone());
        migrate_layout(&p2);
        assert_eq!(p2.instance_game_dir("hayatta-kalma"), game);
        let _ = std::fs::remove_dir_all(&root);
    }
    #[test]
    fn maven() {
        assert_eq!(
            path_to_url_segment(&maven_path("net.fabricmc:fabric-loader:0.16.9").unwrap()),
            "net/fabricmc/fabric-loader/0.16.9/fabric-loader-0.16.9.jar"
        );
        assert_eq!(
            path_to_url_segment(&maven_path("org.lwjgl:lwjgl:3.3.3:natives-linux").unwrap()),
            "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives-linux.jar"
        );
        assert_eq!(
            path_to_url_segment(&maven_path("de.oceanlabs.mcp:mcp_config:1.20.1@zip").unwrap()),
            "de/oceanlabs/mcp/mcp_config/1.20.1/mcp_config-1.20.1.zip"
        );
    }

    #[test]
    fn renames_data_folders_and_keeps_paths_working() {
        let root = std::env::temp_dir().join(format!("west-root-{}", uuid::Uuid::new_v4()));
        let packs = root.join("instances").join("Dünya Paketi");
        std::fs::create_dir_all(packs.join(META_DIR)).unwrap();
        let icon = packs.join(META_DIR).join("icon-1.png");
        std::fs::write(&icon, b"png").unwrap();
        std::fs::write(packs.join(META_DIR).join("instance.json"), serde_json::json!({ "id": "dunya", "name": "Dünya Paketi", "icon": icon.to_string_lossy() }).to_string()).unwrap();
        std::fs::create_dir_all(root.join("meta").join("libraries")).unwrap();
        std::fs::create_dir_all(root.join("tmp")).unwrap();
        std::fs::write(root.join("settings.json"), "{}").unwrap();
        std::fs::write(root.join("wallet.json"), "{}").unwrap();
        std::fs::write(root.join("west-account.json"), "{}").unwrap();
        migrate_root(&root);
        assert!(root.join("Paketler").join("Dünya Paketi").is_dir());
        assert!(root.join("Oyun").join("libraries").is_dir());
        assert!(!root.join("instances").exists() && !root.join("meta").exists());
        assert!(root.join("Ayarlar").join("settings.json").is_file());
        assert!(root.join("Ayarlar").join("west-account.json").is_file(), "West hesabı korunur");
        assert!(!root.join("wallet.json").exists() && !root.join("tmp").exists());
        let v: serde_json::Value = serde_json::from_slice(&std::fs::read(root.join("Paketler/Dünya Paketi/.west/instance.json")).unwrap()).unwrap();
        assert!(PathBuf::from(v["icon"].as_str().unwrap()).is_file(), "simge yolu yeni klasörü gösterir");
        // İkinci çalıştırma bir şey bozmaz
        migrate_root(&root);
        assert!(root.join("Paketler").join("Dünya Paketi").is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }
}
