use crate::error::{AppError, Result};
use crate::instance::{Instance, InstanceManager, NewInstance};
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub fn list_instances(state: State<'_, AppState>) -> Result<Vec<Instance>> {
    InstanceManager::new(&state.paths).list()
}

#[tauri::command]
pub fn get_instance(state: State<'_, AppState>, id: String) -> Result<Instance> {
    InstanceManager::new(&state.paths).get(&id)
}

#[tauri::command]
pub fn create_instance(state: State<'_, AppState>, req: NewInstance) -> Result<Instance> {
    InstanceManager::new(&state.paths).create(req)
}

#[tauri::command]
pub fn update_instance(state: State<'_, AppState>, instance: Instance) -> Result<Instance> {
    let mgr = InstanceManager::new(&state.paths);
    let current = mgr.get(&instance.id)?;
    // MC sürümü veya loader değişirse yeniden kurulum gerekir.
    let mut next = instance;
    if current.mc_version != next.mc_version
        || current.loader.kind != next.loader.kind
        || current.loader.version != next.loader.version
    {
        next.version_id = None;
    }
    mgr.save(&next)?;
    // Ad değiştiyse klasör de yeni adı alsın (oyun açıkken dosyalar kilitli olabilir; o zaman sonra)
    if current.name != next.name && !state.running.lock().contains_key(&next.id) {
        mgr.rename_folder(&next.id, &next.name);
    }
    Ok(next)
}

#[tauri::command]
pub fn clone_instance(state: State<'_, AppState>, id: String, name: String, include_worlds: bool) -> Result<Instance> {
    InstanceManager::new(&state.paths).clone_instance(&id, &name, include_worlds)
}

#[tauri::command]
pub fn make_template(state: State<'_, AppState>, id: String, name: String) -> Result<Instance> {
    InstanceManager::new(&state.paths).make_template(&id, &name)
}

#[tauri::command]
pub fn create_from_template(state: State<'_, AppState>, template_id: String, name: String) -> Result<Instance> {
    InstanceManager::new(&state.paths).from_template(&template_id, &name)
}

#[tauri::command]
pub async fn delete_instance(state: State<'_, AppState>, id: String) -> Result<()> {
    if state.running.lock().contains_key(&id) {
        return Err(AppError::msg(crate::i18n::t("Çalışan bir instance silinemez")));
    }
    // Büyük klasörler arayüzü dondurmasın: silme arka plan iş parçacığında yapılır
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || InstanceManager::new(&paths).delete(&id))
        .await
        .map_err(|e| AppError::msg(e.to_string()))?
}

#[tauri::command]
pub async fn list_trash(state: State<'_, AppState>) -> Result<Vec<crate::instance::trash::TrashItem>> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || InstanceManager::new(&paths).trash_list()).await.map_err(|e| AppError::msg(e.to_string()))
}

#[tauri::command]
pub async fn restore_trash(state: State<'_, AppState>, key: String) -> Result<Instance> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || InstanceManager::new(&paths).trash_restore(&key)).await.map_err(|e| AppError::msg(e.to_string()))?
}

#[tauri::command]
pub async fn purge_trash(state: State<'_, AppState>, key: Option<String>) -> Result<()> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || {
        let m = InstanceManager::new(&paths);
        match key {
            Some(k) => m.trash_purge(&k),
            None => m.trash_empty(),
        }
    })
    .await
    .map_err(|e| AppError::msg(e.to_string()))?
}

#[tauri::command]
pub fn instance_path(state: State<'_, AppState>, id: String) -> String {
    state.paths.instance_game_dir(&id).display().to_string()
}

/// Instance simgesi veya banner'ı: seçilen görsel instance klasörüne kopyalanır.
/// `path = None` → kaldır (prosedürel görünüme dön).
#[tauri::command]
pub fn set_instance_image(state: State<'_, AppState>, id: String, kind: String, path: Option<String>) -> Result<Instance> {
    let mgr = InstanceManager::new(&state.paths);
    let mut inst = mgr.get(&id)?;
    let dir = state.paths.instance_dir(&id);
    let prefix = match kind.as_str() {
        "icon" => "icon",
        "banner" => "banner",
        _ => return Err(AppError::msg(crate::i18n::t("Geçersiz görsel türü"))),
    };
    // Eski kopyaları temizle
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            if e.file_name().to_string_lossy().starts_with(&format!("{prefix}-")) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
    let stored = match path {
        None => None,
        Some(p) => {
            let src = std::path::PathBuf::from(&p);
            let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !["png", "jpg", "jpeg", "webp", "gif"].contains(&ext.as_str()) {
                return Err(AppError::msg(crate::i18n::t("Yalnızca PNG, JPG, WEBP veya GIF görseller kullanılabilir")));
            }
            if std::fs::metadata(&src)?.len() > 12 * 1024 * 1024 {
                return Err(AppError::msg(crate::i18n::t("Görsel en fazla 12 MB olabilir")));
            }
            // Dosya adına zaman damgası: arayüz önbelleği eski görseli göstermesin
            let dest = dir.join(format!("{prefix}-{}.{ext}", chrono::Utc::now().timestamp_millis()));
            std::fs::copy(&src, &dest)?;
            Some(dest.display().to_string())
        }
    };
    if prefix == "icon" {
        inst.icon = stored;
    } else {
        inst.banner = stored;
    }
    mgr.save(&inst)?;
    Ok(inst)
}

// ───────── Oyun modları (Build / PvP …) ─────────

use crate::instance::modes::{self, ApplyReport, GameMode, Modes};

fn not_running(state: &AppState, id: &str) -> Result<()> {
    if state.running.lock().contains_key(id) {
        return Err(AppError::msg(crate::i18n::t("Oyun açıkken mod değiştirilemez; önce oyunu kapat.")));
    }
    Ok(())
}

#[tauri::command]
pub fn list_modes(state: State<'_, AppState>, id: String) -> Modes {
    modes::load(&state.paths.instance_dir(&id))
}

/// Şu anki açık/kapalı içerikleri (ve isteğe bağlı options.txt'yi) yeni bir mod olarak kaydeder.
/// `mode_id` verilirse o modu günceller.
#[tauri::command]
pub fn save_mode(state: State<'_, AppState>, id: String, mode_id: Option<String>, name: String, icon: String, include_options: bool) -> Result<GameMode> {
    modes::capture(&state.paths.instance_dir(&id), &state.paths.instance_game_dir(&id), mode_id.as_deref(), &name, &icon, include_options)
}

#[tauri::command]
pub fn apply_mode(state: State<'_, AppState>, id: String, mode_id: String) -> Result<ApplyReport> {
    not_running(&state, &id)?;
    modes::apply(&state.paths.instance_dir(&id), &state.paths.instance_game_dir(&id), &mode_id)
}

#[tauri::command]
pub fn rename_mode(state: State<'_, AppState>, id: String, mode_id: String, name: String, icon: String) -> Result<()> {
    modes::rename(&state.paths.instance_dir(&id), &mode_id, &name, &icon)
}

#[tauri::command]
pub fn delete_mode(state: State<'_, AppState>, id: String, mode_id: String) -> Result<()> {
    modes::delete(&state.paths.instance_dir(&id), &mode_id)
}

/// Bir paketin oyun ayarlarını (seçilen gruplar) diğer paketlere kopyalar. `to` boşsa bütün paketlere.
/// Açık paketler atlanır (Minecraft kapanırken options.txt'yi yeniden yazar).
#[tauri::command]
pub fn copy_game_options(state: State<'_, AppState>, from: String, to: Vec<String>, groups: Vec<String>) -> Result<usize> {
    let groups: Vec<String> = groups.into_iter().filter(|g| crate::sharedopts::GROUPS.contains(&g.as_str())).collect();
    if groups.is_empty() {
        return Ok(0);
    }
    let running = state.running.lock().keys().cloned().collect::<std::collections::HashSet<_>>();
    let ids: Vec<String> = if to.is_empty() {
        InstanceManager::new(&state.paths).list()?.into_iter().map(|i| i.id).collect()
    } else {
        to
    };
    let targets: Vec<std::path::PathBuf> = ids.iter().filter(|i| **i != from && !running.contains(*i)).map(|i| state.paths.instance_game_dir(i)).collect();
    crate::sharedopts::copy(&state.paths, &groups, &state.paths.instance_game_dir(&from), &targets).map_err(Into::into)
}
