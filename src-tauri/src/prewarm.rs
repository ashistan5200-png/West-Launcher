//! Önbellek ısıtma: launcher açılınca en son oynanan paketin dosyalarını (oyun jar'ı, kütüphaneler, modlar)
//! arka planda okuyup işletim sisteminin disk önbelleğine alır. "Oyna"ya basınca bu dosyalar diskten
//! değil bellekten gelir; özellikle bilgisayar yeni açıldığında ve yavaş disklerde açılışı belirgin kısaltır.
//! Hiçbir şeyi değiştirmez, yalnızca okur; hata olursa sessizce vazgeçer.

use crate::core::http::Http;
use crate::core::install::resolve_libraries;
use crate::core::manifest::resolve_version;
use crate::core::rules::Features;
use crate::instance::InstanceManager;
use crate::paths::Paths;
use std::path::{Path, PathBuf};

/// En fazla bu kadar bayt okunur (çok büyük mod listelerinde belleği boşuna doldurmamak için)
const BUDGET: u64 = 1_500_000_000;

/// Dosyayı baştan sona okuyup atar; okunan bayt sayısını döner.
fn touch(path: &Path) -> u64 {
    match std::fs::File::open(path) {
        Ok(mut f) => std::io::copy(&mut f, &mut std::io::sink()).unwrap_or(0),
        Err(_) => 0,
    }
}

/// Isıtılacak dosyaların listesi: oyun jar'ı, kütüphaneler, natives arşivleri, modlar.
pub async fn files_to_warm(http: &Http, paths: &Paths) -> Vec<PathBuf> {
    let Ok(list) = InstanceManager::new(paths).list() else { return Vec::new() };
    let Some(inst) = list.into_iter().find(|i| i.last_played.is_some() && i.version_id.is_some()) else { return Vec::new() };
    let vid = inst.version_id.clone().unwrap_or_default();
    // Ağa çıkmamak için sürüm dosyası yerelde yoksa vazgeç
    if !paths.version_json(&vid).exists() {
        return Vec::new();
    }
    let Ok(version) = resolve_version(http, paths, &vid).await else { return Vec::new() };
    let libs = resolve_libraries(paths, &version.libraries, &Features::default());
    let mut files = vec![paths.version_jar(version.client_jar_id())];
    files.extend(libs.classpath.iter().cloned());
    files.extend(libs.natives.iter().cloned());
    if let Ok(rd) = std::fs::read_dir(paths.instance_game_dir(&inst.id).join("mods")) {
        let mut mods: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "jar")).collect();
        mods.sort();
        files.extend(mods);
    }
    files
}

/// Dosyaları bütçe dolana dek okur (bloklayıcı; arka plan iş parçacığında çağrılır).
pub fn read_all(files: &[PathBuf], budget: u64) -> u64 {
    let mut total = 0u64;
    for f in files {
        if total >= budget {
            break;
        }
        total += touch(f);
    }
    total
}

pub async fn warm(http: Http, paths: Paths) {
    let files = files_to_warm(&http, &paths).await;
    if files.is_empty() {
        return;
    }
    let t = std::time::Instant::now();
    let n = files.len();
    let read = tokio::task::spawn_blocking(move || read_all(&files, BUDGET)).await.unwrap_or(0);
    tracing::info!("önbellek ısıtıldı: {n} dosya, {} MB, {} ms", read / 1_000_000, t.elapsed().as_millis());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_files_within_budget_and_ignores_missing() {
        let dir = std::env::temp_dir().join(format!("west-prewarm-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a.jar"), dir.join("b.jar"));
        std::fs::write(&a, vec![1u8; 1000]).unwrap();
        std::fs::write(&b, vec![2u8; 1000]).unwrap();
        let missing = dir.join("yok.jar");
        assert_eq!(read_all(&[missing.clone(), a.clone(), b.clone()], u64::MAX), 2000);
        // bütçe dolunca durur
        assert_eq!(read_all(&[a, b], 1000), 1000);
        assert_eq!(touch(&missing), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
