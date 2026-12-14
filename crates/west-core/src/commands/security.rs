//! Gizli anahtarlar (CurseForge) ve launcher kilidi
use crate::error::Result;
use crate::secrets::{SecretStatus, Secrets};
use crate::state::AppState;

pub fn secret_status(state: &AppState) -> SecretStatus {
    Secrets::load(&state.paths.root).status()
}

/// `name`: "curseforge". Boş değer anahtarı siler.
pub fn set_secret(state: &AppState, name: String, value: String) -> Result<SecretStatus> {
    let mut s = Secrets::load(&state.paths.root);
    let v = Some(value.trim().to_string()).filter(|v| !v.is_empty());
    match name.as_str() {
        "curseforge" => s.curseforge_api_key = v,
        _ => return Err(crate::error::AppError::msg("bilinmeyen anahtar")),
    }
    s.save(&state.paths.root)?;
    Ok(s.status())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LockStatus {
    pub has_password: bool,
}

pub fn lock_status(state: &AppState) -> LockStatus {
    LockStatus { has_password: Secrets::load(&state.paths.root).launcher_password.is_some() }
}

/// `None` veya boş → kilidi kaldırır.
pub fn set_launcher_password(state: &AppState, password: Option<String>) -> Result<LockStatus> {
    let mut s = Secrets::load(&state.paths.root);
    s.launcher_password = match password.filter(|p| !p.is_empty()) {
        Some(p) => Some(crate::secrets::hash_password(&p)?),
        None => None,
    };
    s.save(&state.paths.root)?;
    Ok(LockStatus { has_password: s.launcher_password.is_some() })
}

pub async fn verify_launcher_password(state: &AppState, password: String) -> Result<bool> {
    let hash = Secrets::load(&state.paths.root).launcher_password;
    // Argon2 bilinçli olarak yavaştır; arayüzü bloklamamak için ayrı iş parçacığında
    Ok(match hash {
        Some(h) => tokio::task::spawn_blocking(move || crate::secrets::verify_password(&password, &h)).await.unwrap_or(false),
        None => true,
    })
}

/// "Şifremi unuttum": kilidi kaldırır ve güvenlik için kayıtlı hesapları siler
/// (kurtarma yolu kilidin hesap çalmaya dönüşmesini engeller).
pub fn reset_launcher_lock(state: &AppState) -> Result<()> {
    let mut s = Secrets::load(&state.paths.root);
    s.launcher_password = None;
    s.save(&state.paths.root)?;
    let _ = std::fs::remove_file(state.paths.accounts_file());
    Ok(())
}
