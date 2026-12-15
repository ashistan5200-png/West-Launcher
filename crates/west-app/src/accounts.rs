//! Hesaplar: offline hesap ekleme, Microsoft cihaz kodu girişi, etkin hesap seçimi

use crate::{AccountItem, App};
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
}

pub fn demo(app: &App) {
    app.set_acc_items(ModelRc::new(VecModel::from(vec![
        AccountItem { letter: "W".into(), uuid: "1".into(), name: "WestOyuncu".into(), microsoft: true, active: true },
        AccountItem { letter: "M".into(), uuid: "2".into(), name: "Misafir".into(), microsoft: false, active: false },
    ])));
    app.set_acc_active("WestOyuncu".into());
}
