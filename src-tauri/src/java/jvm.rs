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

/// Sınıf verisi arşivi (AppCDS): ilk açılışta oyun çıkarken kendiliğinden üretilir, sonraki açılışlar hızlanır.
/// Yalnızca Java 19+ (bayrak eski sürümlerde tanınmaz, JVM açılmazdı). Kullanıcı kendi CDS ayarını verdiyse
/// ya da klasör oluşturulamıyorsa hiçbir bayrak eklenmez; oyun her durumda eskisi gibi açılır.
pub fn cds_flags(java_major: u32, user_args: &[String], dir: &std::path::Path) -> Vec<String> {
    let user_cds = user_args.iter().any(|a| a.contains("SharedArchiveFile") || a.contains("Xshare") || a.contains("ArchiveClassesAt"));
    if java_major < 19 || user_cds || std::fs::create_dir_all(dir).is_err() {
        return Vec::new();
    }
    let file = dir.join(format!("java{java_major}.jsa"));
    vec!["-XX:+AutoCreateSharedArchive".into(), format!("-XX:SharedArchiveFile={}", file.display())]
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
    fn cds_only_on_new_java_and_respects_user_flags() {
        let d = std::env::temp_dir().join(format!("west-cds-{}", std::process::id()));
        assert!(cds_flags(17, &[], &d).is_empty());
        assert!(cds_flags(21, &["-XX:SharedArchiveFile=x.jsa".to_string()], &d).is_empty());
        assert!(cds_flags(21, &["-Xshare:off".to_string()], &d).is_empty());
        let f = cds_flags(21, &[], &d);
        assert_eq!(f[0], "-XX:+AutoCreateSharedArchive");
        assert!(f[1].starts_with("-XX:SharedArchiveFile=") && f[1].ends_with("java21.jsa"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn no_pretouch_flag() {
        let p = optimize(21, &hardware(), 4096);
        assert!(!p.flags.iter().any(|f| f.contains("AlwaysPreTouch")));
    }
}
