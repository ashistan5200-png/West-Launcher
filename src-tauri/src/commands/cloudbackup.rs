//! Bulut yedeği komutları
use crate::cloudbackup::{self, CloudList};
use crate::error::Result;
use crate::instance::Instance;
use crate::state::AppState;
use tauri::State;

#[tauri::command]
pub async fn cloud_backup_list(state: State<'_, AppState>) -> Result<CloudList> {
    cloudbackup::list(&state).await
}

#[tauri::command]
pub async fn cloud_backup_instance(state: State<'_, AppState>, instance_id: String) -> Result<()> {
    cloudbackup::backup_instance(&state, &instance_id).await
}

#[tauri::command]
pub async fn cloud_backup_world(state: State<'_, AppState>, instance_id: String, world: String) -> Result<()> {
    cloudbackup::backup_world(&state, &instance_id, &world).await
}

#[tauri::command]
pub async fn cloud_restore_instance(state: State<'_, AppState>, id: String) -> Result<Instance> {
    cloudbackup::restore_instance(&state, &id).await
}

#[tauri::command]
pub async fn cloud_restore_world(state: State<'_, AppState>, id: String, target: String) -> Result<String> {
    cloudbackup::restore_world(&state, &id, &target).await
}

#[tauri::command]
pub async fn cloud_backup_delete(state: State<'_, AppState>, id: String) -> Result<()> {
    cloudbackup::delete(&state, &id).await
}
