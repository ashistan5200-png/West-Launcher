use parking_lot::RwLock;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Yeni düzende launcher'ın paket dosyaları (instance.json, yedek dizini, natives…) oyun klasörünün içindeki
/// bu alt klasörde durur: `instances/Hayatta Kalma 26.2/.west/`. Oyun dosyaları doğrudan paket klasöründe.
pub const META_DIR: &str = ".west";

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

    pub fn default_root() -> PathBuf {
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."));
        let root = base.join("WestLauncher");
        // Eski "ShardLauncher" geliştirme verisini bir kereliğine taşı
        let legacy = base.join("ShardLauncher");
        if !root.exists() && legacy.exists() {
            let _ = std::fs::rename(&legacy, &root);
        }
        root
    }

    pub fn ensure(&self) -> std::io::Result<()> {
        for d in [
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

    pub fn meta(&self) -> PathBuf { self.root.join("meta") }
    pub fn versions(&self) -> PathBuf { self.meta().join("versions") }
    pub fn libraries(&self) -> PathBuf { self.meta().join("libraries") }
    pub fn assets(&self) -> PathBuf { self.meta().join("assets") }
    pub fn instances(&self) -> PathBuf { self.root.join("instances") }
    pub fn java_runtimes(&self) -> PathBuf { self.root.join("java") }
    pub fn backups(&self) -> PathBuf { self.root.join("backups") }
    pub fn cache(&self) -> PathBuf { self.root.join("cache") }
    pub fn settings_file(&self) -> PathBuf { self.root.join("settings.json") }
    pub fn accounts_file(&self) -> PathBuf { self.root.join("accounts.json") }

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
    if !target.starts_with(paths.instances()) {
        return Err(std::io::Error::other("geçersiz hedef"));
    }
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
        let old = root.join("instances").join("hayatta-kalma");
        std::fs::create_dir_all(old.join("minecraft").join("saves").join("Dünya")).unwrap();
        std::fs::write(old.join("instance.json"), r#"{"id":"hayatta-kalma","name":"Hayatta Kalma"}"#).unwrap();
        std::fs::write(old.join("content.json"), "[]").unwrap();
        std::fs::write(old.join("minecraft").join("options.txt"), "fov:0").unwrap();
        // Ad ile aynı klasör adına sahip başka bir paket (çakışma)
        std::fs::create_dir_all(root.join("instances").join("Hayatta Kalma")).unwrap();
        let p = Paths::new(root.clone());
        migrate_layout(&p);
        let game = p.instance_game_dir("hayatta-kalma");
        assert_eq!(game, root.join("instances").join("Hayatta Kalma (2)"));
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
}
