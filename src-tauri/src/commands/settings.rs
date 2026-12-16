use crate::error::{AppError, Result};
use crate::java::jvm::{hardware, Hardware};
use crate::settings::Settings;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Settings {
    state.settings.read().clone()
}

#[tauri::command]
pub fn save_settings(state: State<'_, AppState>, settings: Settings) -> Result<()> {
    settings.save(&state.paths.settings_file())?;
    crate::i18n::set_lang(&settings.language);
    state.discord.send(crate::discord::Presence::Configure { client_id: settings.discord_client_id.clone(), enabled: settings.discord_rpc });
    *state.settings.write() = settings;
    Ok(())
}

/// Discord durumunda launcher'da ne yapıldığını gösterir (sayfa anahtarı: home, library, browse…)
#[tauri::command]
pub fn discord_page(state: State<'_, AppState>, page: String) {
    state.discord.send(crate::discord::Presence::Idle { page });
}

#[tauri::command]
pub fn get_hardware() -> Hardware {
    hardware()
}

#[tauri::command]
pub fn get_data_dir(state: State<'_, AppState>) -> String {
    state.paths.root.display().to_string()
}

/// İndirme önbelleğinin boyutu (bayt)
#[tauri::command]
pub async fn cache_size(state: State<'_, AppState>) -> Result<u64> {
    let dir = state.paths.cache();
    Ok(tokio::task::spawn_blocking(move || {
        walkdir::WalkDir::new(dir).into_iter().flatten().filter_map(|e| e.metadata().ok()).filter(|m| m.is_file()).map(|m| m.len()).sum()
    })
    .await
    .unwrap_or(0))
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackSize {
    pub id: String,
    pub name: String,
    pub size: u64,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageArea {
    pub key: String,
    pub size: u64,
    pub path: String,
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StorageReport {
    pub total: u64,
    pub packs: Vec<PackSize>,
    pub areas: Vec<StorageArea>,
}

/// Veri klasörünün dökümü: paket başına boyut ve ortak klasörler (oyun dosyaları, Java, yedekler, önbellek, çöp)
#[tauri::command]
pub async fn storage_report(state: State<'_, AppState>) -> Result<StorageReport> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        use crate::util::dir_size;
        let mut packs: Vec<PackSize> = crate::instance::InstanceManager::new(&paths)
            .list()
            .unwrap_or_default()
            .into_iter()
            .map(|i| PackSize { size: dir_size(&paths.instance_root(&i.id)), id: i.id, name: i.name })
            .collect();
        packs.sort_by_key(|p| std::cmp::Reverse(p.size));
        let area = |key: &str, path: std::path::PathBuf, size: u64| StorageArea { key: key.into(), size, path: path.display().to_string() };
        let areas = vec![
            area("packs", paths.instances(), packs.iter().map(|p| p.size).sum()),
            area("game", paths.meta(), dir_size(&paths.meta())),
            area("java", paths.java_runtimes(), dir_size(&paths.java_runtimes())),
            area("backups", paths.backups(), dir_size(&paths.backups())),
            area("skins", paths.root.join(crate::paths::DIR_SKINS), dir_size(&paths.root.join(crate::paths::DIR_SKINS))),
            area("cache", paths.cache(), dir_size(&paths.cache())),
            area("trash", paths.trash(), dir_size(&paths.trash())),
        ];
        let total = areas.iter().map(|a| a.size).sum();
        StorageReport { total, packs, areas }
    })
    .await
    .map_err(|e| crate::error::AppError::msg(e.to_string()))
}

/// İndirme önbelleğini temizler (sürüm listeleri, geçici indirmeler); oyun dosyaları ve instance'lar etkilenmez
#[tauri::command]
pub async fn clear_cache(state: State<'_, AppState>) -> Result<()> {
    let dir = state.paths.cache();
    tokio::task::spawn_blocking(move || {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                let _ = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
            }
        }
    })
    .await
    .map_err(|e| crate::error::AppError::msg(e.to_string()))?;
    Ok(())
}

/// Ayarları varsayılana döndürür (dil ve ilk açılış durumu korunur)
#[tauri::command]
pub fn reset_settings(state: State<'_, AppState>) -> Result<Settings> {
    let old = state.settings.read().clone();
    let s = Settings { language: old.language, onboarding_done: old.onboarding_done, ..Settings::default() };
    s.save(&state.paths.settings_file())?;
    *state.settings.write() = s.clone();
    Ok(s)
}

/// Rust sürümü bu uygulamanın yanında kurulu mu (geçiş düğmesi yalnızca o zaman görünür)
#[tauri::command]
pub fn rust_available() -> bool {
    let name = if cfg!(windows) { "west-client.exe" } else { "west-client" };
    std::env::current_exe().map(|me| me.with_file_name(name).exists()).unwrap_or(false)
}

/// Yan yana kurulu Rust sürümünü açar ve bu launcher'ı kapatır (veriler ortak, kayıp olmaz)
#[tauri::command]
pub fn switch_launcher(app: tauri::AppHandle) -> Result<()> {
    let me = std::env::current_exe()?;
    let name = if cfg!(windows) { "west-client.exe" } else { "west-client" };
    let other = me.with_file_name(name);
    if !other.exists() {
        return Err(AppError::msg(crate::i18n::t("Rust sürümü bu uygulamanın yanında kurulu değil.")));
    }
    // --stay: Rust sürümü bu kez klasiğe dönmeden açık kalsın
    std::process::Command::new(other).arg("--stay").spawn()?;
    app.exit(0);
    Ok(())
}
