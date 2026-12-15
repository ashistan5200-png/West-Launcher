use crate::error::{AppError, Result};
use crate::screenshots::{self, guard, make_thumb, Screenshot};
use crate::state::AppState;
use base64::Engine;
use serde::Serialize;
use crate::host::AppHandle;

pub const EV_THUMB: &str = "screenshot-thumb";
pub const EV_TAKEN: &str = "screenshot-taken";

/// Ekran görüntüsünü bağlantıyla paylaş (West hesabı gerekir). 8 MB'ı aşan PNG, JPEG olarak küçültülür.
pub async fn share_screenshot(state: &AppState, path: String) -> Result<String> {
    let p = guard(&state.paths, &path)?;
    let (bytes, ext) = tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, &'static str)> {
        let raw = std::fs::read(&p)?;
        let is_png = raw.starts_with(b"\x89PNG");
        if is_png && raw.len() <= 7 * 1024 * 1024 {
            return Ok((raw, "png"));
        }
        let img = image::load_from_memory(&raw).map_err(|e| AppError::msg(e.to_string()))?.to_rgb8();
        let mut out = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&img).map_err(|e| AppError::msg(e.to_string()))?;
        Ok((out, "jpg"))
    })
    .await
    .map_err(|e| AppError::msg(e.to_string()))??;
    crate::cloud::share_shot(&state.http, &state.paths.root, bytes, ext).await
}

pub fn list_screenshots(state: &AppState, instance_id: Option<String>) -> Result<Vec<Screenshot>> {
    screenshots::list(&state.paths, instance_id.as_deref())
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct ThumbReady {
    path: String,
    thumb: Option<String>,
}

/// Eksik küçük resimleri tek bir arka plan iş parçacığında sırayla üretir
/// (CPU'yu boğmamak için paralel değil); her biri hazır oldukça olay gönderir.
pub fn generate_thumbs(app: AppHandle, paths: Vec<String>) {
    std::thread::spawn(move || {
        let st = app.state::<AppState>();
        for p in paths {
            let thumb = guard(&st.paths, &p).and_then(|f| make_thumb(&st.paths, &f)).ok().map(|t| t.display().to_string());
            let _ = app.emit(EV_THUMB, ThumbReady { path: p, thumb });
        }
    });
}

/// Orijinal görüntü baytları (düzenleyici için). İkili yanıt: base64 yükü yok,
/// ve blob: URL olarak açıldığı için tuval "kirlenmez".
pub fn read_screenshot(state: &AppState, path: String) -> Result<Vec<u8>> {
    let p = guard(&state.paths, &path)?;
    Ok(std::fs::read(p)?)
}

pub fn copy_screenshot(app: AppHandle, state: &AppState, path: String) -> Result<()> {
    let p = guard(&state.paths, &path)?;
    let bytes = std::fs::read(&p).map_err(|e| AppError::msg(crate::i18n::tf("görüntü okunamadı: {0}", &[&e])))?;
    app.0.copy_png(&bytes).map_err(|e| AppError::msg(crate::i18n::tf("panoya kopyalanamadı: {0}", &[&e])))
}

/// Düzenleyicinin ürettiği PNG'yi (base64) doğrudan panoya koyar.
pub fn copy_png_bytes(app: AppHandle, png_base64: String) -> Result<()> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(png_base64).map_err(|e| AppError::msg(e.to_string()))?;
    app.0.copy_png(&bytes).map_err(|e| AppError::msg(crate::i18n::tf("panoya kopyalanamadı: {0}", &[&e])))
}

pub fn export_screenshot(state: &AppState, path: String, dest: String) -> Result<()> {
    let p = guard(&state.paths, &path)?;
    std::fs::copy(p, dest)?;
    Ok(())
}

/// Silme işletim sisteminin çöp kutusuna gider; yanlışlıkla silinen geri alınabilir.
pub fn delete_screenshot(state: &AppState, path: String) -> Result<()> {
    let p = guard(&state.paths, &path)?;
    // Çöp Kutusu kullanılamıyorsa dosya kalıcı silinmez; hata bildirilir
    trash::delete(&p).map_err(|e| AppError::msg(crate::i18n::tf("Çöp Kutusu'na taşınamadı, dosya silinmedi: {0}", &[&e])))
}

pub fn save_screenshot_edit(state: &AppState, source: String, png_base64: String) -> Result<Screenshot> {
    let p = guard(&state.paths, &source)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(png_base64).map_err(|e| AppError::msg(e.to_string()))?;
    let out = screenshots::save_edit(&p, &bytes)?;
    let out_s = out.display().to_string();
    screenshots::list(&state.paths, None)?
        .into_iter()
        .find(|s| std::fs::canonicalize(&s.path).ok().as_deref() == Some(out.as_path()) || s.path == out_s)
        .ok_or_else(|| AppError::msg(crate::i18n::t("kaydedilen dosya bulunamadı")))
}

pub fn screenshots_folder(state: &AppState, instance_id: String) -> String {
    let dir = state.paths.instance_game_dir(&instance_id).join("screenshots");
    let _ = std::fs::create_dir_all(&dir);
    dir.display().to_string()
}

/// Düzenleyiciden gelen PNG'yi kullanıcının seçtiği yere yazar (dışa aktar).
pub fn export_png(dest: String, png_base64: String) -> Result<()> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(png_base64).map_err(|e| AppError::msg(e.to_string()))?;
    let png = bytes.len() >= 8 && &bytes[..8] == b"\x89PNG\r\n\x1a\n";
    let jpg = bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF];
    if !png && !jpg {
        return Err(AppError::msg(crate::i18n::t("geçersiz PNG")));
    }
    std::fs::write(dest, bytes)?;
    Ok(())
}
