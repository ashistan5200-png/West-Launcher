//! Bulut yedeği komutları
use crate::cloudbackup::{self, CloudList};
use crate::error::Result;
use crate::instance::Instance;
use crate::state::AppState;

pub async fn cloud_backup_list(state: &AppState) -> Result<CloudList> {
    cloudbackup::list(&state).await
}

pub async fn cloud_backup_instance(state: &AppState, instance_id: String) -> Result<()> {
    cloudbackup::backup_instance(&state, &instance_id).await
}

pub async fn cloud_backup_world(state: &AppState, instance_id: String, world: String) -> Result<()> {
    cloudbackup::backup_world(&state, &instance_id, &world).await
}

pub async fn cloud_restore_instance(state: &AppState, id: String) -> Result<Instance> {
    cloudbackup::restore_instance(&state, &id).await
}

pub async fn cloud_restore_world(state: &AppState, id: String, target: String) -> Result<String> {
    cloudbackup::restore_world(&state, &id, &target).await
}

pub async fn cloud_backup_delete(state: &AppState, id: String) -> Result<()> {
    cloudbackup::delete(&state, &id).await
}
