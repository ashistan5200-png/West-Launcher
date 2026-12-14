use crate::error::Result;
use crate::news::{self, AssetDiff, ModUpdate, PatchNote};
use crate::state::AppState;

pub async fn news_patch_notes(state: &AppState) -> Result<Vec<PatchNote>> {
    news::patch_notes(&state.http, &state.paths, 60).await
}

pub async fn news_patch_body(state: &AppState, content_path: String) -> Result<String> {
    news::patch_note_body(&state.http, &content_path).await
}

pub async fn news_mod_updates(state: &AppState) -> Result<Vec<ModUpdate>> {
    news::mod_updates(&state.http, 40).await
}

pub async fn news_asset_diff(state: &AppState, version: String, base: Option<String>) -> Result<AssetDiff> {
    news::diff_assets(&state.http, &state.paths, &version, base).await
}

/// Doku PNG'si — ikili yanıt (önizleme ve indirme için)
pub fn news_texture(state: &AppState, version: String, path: String) -> Result<Vec<u8>> {
    Ok((news::read_texture(&state.paths, &version, &path)?))
}

/// Ses .ogg — ikili yanıt
pub async fn news_sound(state: &AppState, hash: String) -> Result<Vec<u8>> {
    Ok((news::read_sound(&state.http, &state.paths, &hash).await?))
}

/// Seçilen dosyayı kullanıcının belirlediği yere kaydeder.
pub async fn news_export(state: &AppState, dest: String, version: Option<String>, path: Option<String>, hash: Option<String>) -> Result<()> {
    let bytes = match (hash, version, path) {
        (Some(h), _, _) => news::read_sound(&state.http, &state.paths, &h).await?,
        (None, Some(v), Some(p)) => news::read_texture(&state.paths, &v, &p)?,
        _ => return Err(crate::error::AppError::msg(crate::i18n::t("dışa aktarılacak dosya belirtilmedi"))),
    };
    std::fs::write(dest, bytes)?;
    Ok(())
}
