//! "Birlikte oyna" davetleri: westclient://katil/KOD bağlantıları ve kurulum
use crate::error::{AppError, Result};
use crate::instance::Instance;
use crate::invite::{self, InviteInfo};
use crate::state::AppState;
use crate::host::{AppHandle, Emitter, Manager};

/// Arayüze giden olay: davet kodu
pub const EV_INVITE: &str = "west-invite";

/// Arayüze giden olay: masaüstü kısayolundan başlatılacak paket
pub const EV_PLAY: &str = "west-play";

fn focus(app: &AppHandle) {
    app.0.window(crate::host::WindowCmd::Show);
    app.0.window(crate::host::WindowCmd::Focus);
}

pub fn handle(app: &AppHandle, url: &str) {
    if let Some(link) = crate::shortcut::parse(url) {
        *app.state::<AppState>().pending_play.lock() = Some(link.clone());
        let _ = app.emit(EV_PLAY, link);
        focus(app);
        return;
    }
    let Some(code) = invite::code_from_url(url) else { return };
    // Arayüz henüz yüklenmemiş olabilir: kodu sakla, olayı da gönder
    *app.state::<AppState>().pending_invite.lock() = Some(code.clone());
    let _ = app.emit(EV_INVITE, code);
    focus(app);
}


pub fn take_pending_invite(state: &AppState) -> Option<String> {
    state.pending_invite.lock().take()
}

pub fn take_pending_play(state: &AppState) -> Option<crate::shortcut::PlayLink> {
    state.pending_play.lock().take()
}

/// Paket (ya da paketteki bir dünya/sunucu) için masaüstü kısayolu oluşturur; dosya yolunu döndürür
pub fn create_shortcut(state: &AppState, instance_id: String, join: Option<String>) -> Result<String> {
    if join.as_deref().is_some_and(|j| !crate::shortcut::valid_join(j)) {
        return Err(AppError::msg(crate::i18n::t("Geçersiz istek")));
    }
    let inst = crate::instance::InstanceManager::new(&state.paths).get(&instance_id)?;
    Ok(crate::shortcut::create(&inst, join.as_deref())?.to_string_lossy().to_string())
}

pub async fn invite_info(state: &AppState, code: String) -> Result<InviteInfo> {
    invite::info(&state, &code).await
}

pub async fn invite_install(state: &AppState, code: String) -> Result<Instance> {
    state.pending_invite.lock().take();
    invite::install(&state, &code).await
}
