//! Donanım farkındalıklı JVM optimizatörü.

use serde::Serialize;
use sysinfo::System;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hardware {
    pub total_memory_mb: u64,
    pub available_memory_mb: u64,
    pub logical_cores: usize,
    pub cpu_brand: String,
}

pub fn hardware() -> Hardware {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    Hardware {
        total_memory_mb: sys.total_memory() / 1024 / 1024,
        available_memory_mb: sys.available_memory() / 1024 / 1024,
        logical_cores: sys.cpus().len().max(1),
        cpu_brand: sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
pub enum Gc {
    GenerationalZgc,
    G1,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JvmProfile {
    pub memory_mb: u32,
    pub gc: Gc,
    pub flags: Vec<String>,
    pub reason: String,
}

/// Mod sayısına ve sisteme göre önerilen heap (MB).
/// Kural: işletim sistemine en az %35 bırak; vanilla 2–4 GB, modlu 4–10 GB.
pub fn recommend_memory(hw: &Hardware, mod_count: usize) -> u32 {
    let total = hw.total_memory_mb as f64;
    let ceiling = (total * 0.65) as u32;
    let want: u32 = match mod_count {
        0 => 2560,
        1..=40 => 4096,
        41..=150 => 6144,
        151..=300 => 8192,
        _ => 10240,
    };
    want.min(ceiling).max(1024) / 256 * 256
}

/// Java sürümü + donanım + heap'e göre GC ve bayrak seti.
/// Oyun istemcisi için ayarlı G1GC: ZGC'nin yük bariyerleri istemcide FPS'i düşürdüğü için kullanılmaz.
/// Duraklama hedefi sunucu ayarlarından (200 ms) çok daha düşük tutulur; kısa ve sık toplamalar takılma yapmaz.
pub fn optimize(java_major: u32, hw: &Hardware, memory_mb: u32) -> JvmProfile {
    let mut flags = vec![
        "-XX:+UnlockExperimentalVMOptions".to_string(),
        "-XX:+DisableExplicitGC".into(),
        "-XX:+ParallelRefProcEnabled".into(),
        "-Dfile.encoding=UTF-8".into(),
    ];
    // Çekirdek sayısına göre eşzamanlı GC iş parçacıkları (oyunun ana iş parçacığına yer bırak)
    let cores = hw.logical_cores.max(2);
    flags.push(format!("-XX:ParallelGCThreads={}", (cores * 5 / 8).clamp(2, 12)));
    flags.push(format!("-XX:ConcGCThreads={}", (cores / 4).clamp(1, 4)));

    // İstemci (oyun) için ayarlı G1: kısa duraklama hedefi, israf payı yüksek tutularak seyrek "karışık"
    // toplamalar, eşzamanlı işaretleme küçük adımlarla (kare süresine yayılmaz). Aikar'ın sunucu ayarları
    // (düşük IHOP, %5 israf) istemcide sürekli arka plan temizliğine ve takılmaya yol açıyordu.
    flags.extend([
        "-XX:+UseG1GC".into(),
        "-XX:MaxGCPauseMillis=37".into(),
        "-XX:G1NewSizePercent=23".into(),
        "-XX:G1MaxNewSizePercent=50".into(),
        "-XX:G1HeapRegionSize=16M".into(),
        "-XX:G1ReservePercent=20".into(),
        "-XX:G1HeapWastePercent=20".into(),
        "-XX:G1MixedGCCountTarget=3".into(),
        "-XX:InitiatingHeapOccupancyPercent=20".into(),
        "-XX:G1MixedGCLiveThresholdPercent=90".into(),
        "-XX:G1RSetUpdatingPauseTimePercent=0".into(),
        "-XX:SurvivorRatio=32".into(),
        "-XX:MaxTenuringThreshold=1".into(),
        "-XX:GCTimeRatio=99".into(),
        "-XX:+PerfDisableSharedMem".into(),
    ]);
    if java_major >= 17 {
        flags.push("-XX:G1SATBBufferEnqueueingThresholdPercent=30".into());
        flags.push("-XX:G1ConcMarkStepDurationMillis=5".into());
    }
    if java_major >= 17 {
        flags.push("-XX:+UseStringDeduplication".into());
    }
    JvmProfile {
        memory_mb,
        gc: Gc::G1,
        flags,
        reason: crate::i18n::tf("Java {0}, {1} MB heap → oyuna göre ayarlı G1GC", &[&java_major, &memory_mb]),
    }
}

/// Akıllı hızlandırma için bilgisayar sınıfı
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    Low,
    Mid,
    High,
}

impl Tier {
    pub fn of(hw: &Hardware) -> Tier {
        if hw.total_memory_mb < 7000 || hw.logical_cores <= 4 {
            Tier::Low
        } else if hw.total_memory_mb >= 15000 && hw.logical_cores >= 12 {
            Tier::High
        } else {
            Tier::Mid
        }
    }
    pub fn slug(self) -> &'static str {
        match self {
            Tier::Low => "low",
            Tier::Mid => "mid",
            Tier::High => "high",
        }
    }
}

/// Akıllı hızlandırmanın ek JVM bayrakları: JIT'e geniş kod önbelleği (uzun oturumlarda derlenmiş kodun
/// atılıp yeniden derlenmesiyle gelen takılmaları önler), Linux'ta şeffaf büyük sayfalar.
pub fn boost_flags(java_major: u32) -> Vec<String> {
    let mut f = vec!["-XX:ReservedCodeCacheSize=400M".to_string(), "-XX:+UseCodeCacheFlushing".into()];
    if java_major >= 17 {
        f.push("-XX:NonNMethodCodeHeapSize=12M".into());
        f.push("-XX:ProfiledCodeHeapSize=194M".into());
        f.push("-XX:NonProfiledCodeHeapSize=194M".into());
    }
    if cfg!(target_os = "linux") {
        f.push("-XX:+UseTransparentHugePages".into());
    }
    f
}

/// Sınıf verisi arşivi (AppCDS): oyun ilk çıkışında kendiliğinden üretilir, sonraki açılışlar hızlanır.
/// Oyunu asla bozmamak için çok katmanlı korunur; herhangi biri tutmazsa hiçbir bayrak eklenmez:
/// - Yalnızca Java 19+ (bayrak eski sürümlerde tanınmaz).
/// - Kullanıcı kendi CDS ayarını verdiyse dokunulmaz.
/// - Arşiv yolu yalnızca ASCII ve boşluksuz olabilir (Windows'ta Türkçe karakterli ya da boşluklu yollar JVM'i bozabiliyor).
/// - Bayrak, bu Java ile gerçekten denenir (`java -version`); açılmazsa ya da takılırsa kullanılmaz.
/// - Bir paketin oyunu bayrakla açılıştan hemen sonra çökerse o paket için kapatılır (`cds-off`).
pub fn cds_flags(java: &std::path::Path, java_major: u32, user_args: &[String], root: &std::path::Path, instance_id: &str, instance_meta: &std::path::Path) -> Vec<String> {
    let user_cds = user_args.iter().any(|a| a.contains("SharedArchiveFile") || a.contains("Xshare") || a.contains("ArchiveClassesAt"));
    if java_major < 19 || user_cds || instance_meta.join(CDS_OFF).exists() {
        return Vec::new();
    }
    let Some(dir) = [root.join("cds"), std::env::temp_dir().join("west-cds")].into_iter().find(|d| plain_path(d)) else {
        return Vec::new();
    };
    if std::fs::create_dir_all(&dir).is_err() || !cds_probe(java, java_major, &dir) {
        return Vec::new();
    }
    let file = dir.join(format!("{:016x}-j{java_major}.jsa", fnv(instance_id)));
    vec!["-XX:+AutoCreateSharedArchive".into(), format!("-XX:SharedArchiveFile={}", file.display())]
}

/// Bir paketin CDS'sini kapatan işaret dosyasının adı (meta klasöründe)
pub const CDS_OFF: &str = "cds-off";

fn plain_path(p: &std::path::Path) -> bool {
    p.to_str().is_some_and(|s| s.is_ascii() && !s.chars().any(char::is_whitespace))
}

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3))
}

/// Bayrağı bu Java ile deneyip sonucu önbelleğe alır (bellekte ve diskte işaret dosyasıyla).
fn cds_probe(java: &std::path::Path, java_major: u32, dir: &std::path::Path) -> bool {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    static SEEN: OnceLock<Mutex<HashMap<String, bool>>> = OnceLock::new();
    let key = format!("{}|{java_major}", java.display());
    let h = fnv(&key);
    let seen = SEEN.get_or_init(Default::default);
    if let Some(v) = seen.lock().ok().and_then(|m| m.get(&key).copied()) {
        return v;
    }
    let ok_file = dir.join(format!("ok-{h:016x}"));
    let ok = ok_file.exists() || {
        let probe = dir.join(format!("probe-{h:016x}.jsa"));
        let mut cmd = std::process::Command::new(java);
        cmd.args(["-XX:+AutoCreateSharedArchive".to_string(), format!("-XX:SharedArchiveFile={}", probe.display()), "-version".to_string()])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000);
        }
        let passed = match cmd.spawn() {
            Ok(mut child) => {
                let end = std::time::Instant::now() + std::time::Duration::from_secs(20);
                loop {
                    match child.try_wait() {
                        Ok(Some(st)) => break st.success(),
                        Ok(None) if std::time::Instant::now() < end => std::thread::sleep(std::time::Duration::from_millis(40)),
                        _ => {
                            let _ = child.kill();
                            let _ = child.wait();
                            break false;
                        }
                    }
                }
            }
            Err(_) => false,
        };
        let _ = std::fs::remove_file(&probe);
        if passed {
            let _ = std::fs::write(&ok_file, b"");
        } else {
            tracing::warn!("sınıf arşivi bu Java ile denenemedi; kullanılmayacak ({})", java.display());
        }
        passed
    };
    if let Ok(mut m) = seen.lock() {
        m.insert(key, ok);
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;
    fn hw(mem: u64, cores: usize) -> Hardware {
        Hardware { total_memory_mb: mem, available_memory_mb: mem / 2, logical_cores: cores, cpu_brand: String::new() }
    }
    #[test]
    fn always_tuned_g1_for_the_client() {
        let p = optimize(21, &hw(32768, 16), 8192);
        assert_eq!(p.gc, Gc::G1);
        assert!(!p.flags.iter().any(|f| f.contains("ZGC")));
        assert!(p.flags.iter().any(|f| f == "-XX:MaxGCPauseMillis=37"));
        assert_eq!(optimize(17, &hw(8192, 4), 4096).gc, Gc::G1);
    }
    #[test]
    fn tiers() {
        assert_eq!(Tier::of(&hw(4096, 8)), Tier::Low);
        assert_eq!(Tier::of(&hw(16384, 4)), Tier::Low);
        assert_eq!(Tier::of(&hw(16384, 8)), Tier::Mid);
        assert_eq!(Tier::of(&hw(32768, 16)), Tier::High);
    }
    #[test]
    fn memory_respects_ceiling() {
        assert!(recommend_memory(&hw(4096, 4), 200) <= 2662);
        assert_eq!(recommend_memory(&hw(32768, 8), 0), 2560);
    }

    #[test]
    fn no_pretouch_flag() {
        let p = optimize(21, &hardware(), 4096);
        assert!(!p.flags.iter().any(|f| f.contains("AlwaysPreTouch")));
    }

    #[test]
    fn cds_guards() {
        let root = std::env::temp_dir().join(format!("west-cds-t-{}", std::process::id()));
        let meta = root.join("meta");
        std::fs::create_dir_all(&meta).unwrap();
        let java = std::path::Path::new("/nonexistent/java");
        // Eski Java, kullanıcı CDS'i ve kapatma işareti: JVM'e hiç dokunulmaz
        assert!(cds_flags(java, 17, &[], &root, "a", &meta).is_empty());
        assert!(cds_flags(java, 21, &["-XX:SharedArchiveFile=x.jsa".to_string()], &root, "a", &meta).is_empty());
        assert!(cds_flags(java, 21, &["-Xshare:off".to_string()], &root, "a", &meta).is_empty());
        // Java denenemezse (bulunamadı) bayrak eklenmez
        assert!(cds_flags(java, 21, &[], &root, "a", &meta).is_empty());
        std::fs::write(meta.join(CDS_OFF), b"").unwrap();
        assert!(cds_flags(java, 21, &[], &root, "a", &meta).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn cds_paths_must_be_plain() {
        assert!(plain_path(std::path::Path::new("/home/u/west/cds")));
        assert!(!plain_path(std::path::Path::new("/home/Çağrı/west/cds")));
        assert!(!plain_path(std::path::Path::new("C:\\Users\\Ali Veli\\cds")));
        assert_eq!(fnv("a"), fnv("a"));
        assert_ne!(fnv("a"), fnv("b"));
    }
}
