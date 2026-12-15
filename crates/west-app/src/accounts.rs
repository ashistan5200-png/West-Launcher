//! Hesaplar: offline hesap ekleme, Microsoft cihaz kodu girişi, etkin hesap seçimi

use slint::ComponentHandle as _;
use crate::{AccountItem, App, Services};
use slint::{ModelRc, VecModel};
use west_core::accounts::{AccountKind, AccountStore};
use west_core::paths::Paths;

pub fn push(app: &App) {
    let store = AccountStore::load(&Paths::new(Paths::default_root()).accounts_file());
    let items: Vec<AccountItem> = store
        .views()
        .into_iter()
        .map(|v| AccountItem { letter: v.username.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(), uuid: v.uuid.into(), name: v.username.into(), microsoft: !matches!(v.kind, AccountKind::Offline), active: v.active })
        .collect();
    let active = items.iter().find(|a| a.active).map(|a| a.name.to_string()).unwrap_or_default();
    app.set_acc_active(active.into());
    app.set_acc_items(ModelRc::new(VecModel::from(items)));
    crate::home::refresh_greeting(app);
}

pub fn demo(app: &App) {
    app.set_acc_items(ModelRc::new(VecModel::from(vec![
        AccountItem { letter: "W".into(), uuid: "1".into(), name: "WestOyuncu".into(), microsoft: true, active: true },
        AccountItem { letter: "M".into(), uuid: "2".into(), name: "Misafir".into(), microsoft: false, active: false },
    ])));
    app.set_acc_active("WestOyuncu".into());
    crate::home::refresh_greeting(app);
}

pub fn wire(app: &App, svc: Option<Services>) {
    push(app);
    let (weak, svc2) = (app.as_weak(), svc.clone());
    app.on_acc_add(move |n| {
        let (Some(a), Some(h)) = (weak.upgrade(), svc2.as_ref()) else { return };
        match h.add_offline(n.to_string()) {
            Ok(()) => a.set_acc_msg("".into()),
            Err(e) => a.set_acc_msg(e.into()),
        }
        push(&a);
    });
    let (weak, svc2) = (app.as_weak(), svc.clone());
    app.on_acc_select(move |u| {
        if let (Some(a), Some(h)) = (weak.upgrade(), svc2.as_ref()) {
            h.set_active(u.to_string());
            push(&a);
        }
    });
    let (weak, svc2) = (app.as_weak(), svc.clone());
    app.on_acc_remove(move |u| {
        if let (Some(a), Some(h)) = (weak.upgrade(), svc2.as_ref()) {
            h.remove_account(u.to_string());
            push(&a);
        }
    });
    app.on_acc_ms(move || {
        if let Some(h) = &svc {
            h.ms_login();
        }
    });
}

pub fn shot(_app: &App, _overlay: &str) {}
