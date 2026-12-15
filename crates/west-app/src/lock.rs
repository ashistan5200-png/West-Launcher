//! Launcher kilidi: açılışta şifre sorulur, doğru şifre girilmeden arayüz kullanılamaz.
//! Kilit yoksa hiçbir şey görünmez. Şifre yalnızca Argon2 özeti olarak saklanır (west-core).

use crate::host::Services;
use crate::i18n::tr;
use crate::{App, LockState};
use slint::ComponentHandle;

/// Kilit durumuna göre şifre ekranını açar
pub fn wire(app: &App, svc: Option<Services>) {
    let Some(svc) = svc else { return };
    let st = app.global::<LockState>();
    st.set_open(svc.lock_set());
    let (weak, s) = (app.as_weak(), svc.clone());
    st.on_unlock(move |pw| {
        let Some(a) = weak.upgrade() else { return };
        let g = a.global::<LockState>();
        if g.get_checking() {
            return;
        }
        g.set_checking(true);
        s.verify_launcher_password(pw.to_string(), |a, ok| {
            let g = a.global::<LockState>();
            g.set_checking(false);
            g.set_error(!ok);
            if ok {
                g.set_open(false);
            }
        });
    });
    let (weak, s) = (app.as_weak(), svc);
    st.on_reset(move || {
        let Some(a) = weak.upgrade() else { return };
        match s.reset_launcher_lock() {
            Ok(()) => {
                let g = a.global::<LockState>();
                g.set_forgot(false);
                g.set_open(false);
                crate::accounts::push(&a);
                crate::settings::lock_changed(false);
            }
            Err(e) => crate::ui_util::toast(&a, "error", &e),
        }
    });
}

/// Ayarlar > Gelişmiş: şifre koy ya da kaldır; sonucu bildirim olarak gösterir
pub fn apply_setting(app: &App, svc: &Services, password: Option<String>) -> bool {
    if let Some(p) = &password {
        if p.chars().count() < 4 {
            crate::ui_util::toast(app, "error", &tr("En az 4 karakter"));
            return svc.lock_set();
        }
    }
    let set = password.is_some();
    match svc.set_launcher_password(password) {
        Ok(has) => {
            crate::ui_util::toast(app, "ok", &tr(if set { "Kilit açıldı. West Client açılışta şifre soracak." } else { "Kilit kaldırıldı." }));
            has
        }
        Err(e) => {
            crate::ui_util::toast(app, "error", &e);
            svc.lock_set()
        }
    }
}

/// `WEST_OVERLAY=lock|lock-error|lock-forgot`
pub fn shot(app: &App, name: &str) {
    let g = app.global::<LockState>();
    g.set_open(true);
    g.set_error(name == "lock-error");
    g.set_forgot(name == "lock-forgot");
}
