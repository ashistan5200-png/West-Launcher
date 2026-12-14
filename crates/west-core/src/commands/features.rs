use crate::commands::progress_emitter;
use crate::content::install::{install, InstallCtx, InstallReport};
use crate::content::{Kind, Source};
use crate::error::{AppError, Result};
use crate::features::{self, FpsItem, PerfReport, Precheck, ServerPrepResult, ServerProbe};
use crate::instance::InstanceManager;
use crate::state::AppState;
use crate::host::{AppHandle, Emitter, Manager};

pub async fn server_probe(address: String) -> Result<ServerProbe> {
    features::probe(&address).await
}

pub async fn server_prep(app: AppHandle, state: &AppState, address: String, name: Option<String>) -> Result<ServerPrepResult> {
    features::server_prep(&state, &address, name, progress_emitter(&app)).await
}

pub async fn fps_plan(state: &AppState, instance_id: String) -> Result<Vec<FpsItem>> {
    let inst = InstanceManager::new(&state.paths).get(&instance_id)?;
    features::fps_plan(&state, &inst).await
}

/// Seçilen performans modlarını kurar (bağımlılıklarıyla); kurulamayanlar rapora yazılır
pub async fn fps_install(app: AppHandle, state: &AppState, instance_id: String, slugs: Vec<String>) -> Result<InstallReport> {
    if state.running.lock().contains_key(&instance_id) {
        return Err(AppError::msg(crate::i18n::t("Instance çalışırken içerik kurulamaz")));
    }
    let inst = InstanceManager::new(&state.paths).get(&instance_id)?;
    let ctx = InstallCtx {
        http: &state.http,
        cf_key: None,
        instance_id: &instance_id,
        instance_dir: state.paths.instance_dir(&instance_id),
        game_dir: state.paths.instance_game_dir(&instance_id),
        mc_version: inst.mc_version.clone(),
        loader: crate::commands::content::loader_slug(inst.loader.kind),
        progress: progress_emitter(&app),
    };
    let mut all = InstallReport { installed: vec![], skipped: vec![], warnings: vec![] };
    for s in slugs {
        match install(&ctx, Source::Modrinth, &s, Kind::Mod).await {
            Ok(r) => {
                all.installed.extend(r.installed);
                all.skipped.extend(r.skipped);
                all.warnings.extend(r.warnings);
            }
            Err(e) => all.warnings.push(format!("{s}: {e}")),
        }
    }
    Ok(all)
}

pub async fn install_precheck(state: &AppState, instance_id: String, project_id: String, title: String) -> Result<Precheck> {
    let inst = InstanceManager::new(&state.paths).get(&instance_id)?;
    features::precheck(&state, &inst, &project_id, &title).await
}

pub fn perf_report(state: &AppState, instance_id: String) -> Result<PerfReport> {
    let inst = InstanceManager::new(&state.paths).get(&instance_id)?;
    Ok(features::perf_report(&state, &inst))
}

/// Ana sayfa: kaldığın dünyalar, kayıtlı sunucular, bu hafta
pub async fn home_summary(state: &AppState) -> Result<crate::home::HomeSummary> {
    let paths = state.paths.clone();
    tokio::task::spawn_blocking(move || crate::home::summary(&paths)).await.map_err(|e| AppError::msg(e.to_string()))
}

// ───────── Arkadaşla paket senkronu ─────────

pub async fn pack_sync_publish(state: &AppState, instance_id: String) -> Result<String> {
    crate::packsync::publish(&state, &instance_id).await
}

pub async fn pack_sync_join(state: &AppState, code: String) -> Result<crate::instance::Instance> {
    crate::packsync::join(&state, &code).await
}

pub async fn pack_sync_status(state: &AppState, instance_id: String) -> Result<crate::packsync::SyncStatus> {
    crate::packsync::status(&state, &instance_id).await
}

pub async fn pack_sync_pull(state: &AppState, instance_id: String) -> Result<crate::livemods::ImportReport> {
    crate::packsync::pull(&state, &instance_id).await
}

pub fn pack_sync_unlink(state: &AppState, instance_id: String) -> Result<()> {
    crate::packsync::unlink(&state, &instance_id)
}

/// Sunucu keşfet listesi (westclient.app/servers.json; ulaşılamazsa launcher'la gelen)
pub async fn server_list(state: &AppState) -> Result<Vec<crate::features::ListedServer>> {
    Ok(crate::features::server_list(&state.http).await)
}
