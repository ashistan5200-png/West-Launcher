//! Arayüz ile çekirdek arasındaki iş katmanı: `Services`, alanlara göre ayrı `impl` bloklarına bölünmüştür.
//! Yeni paketler kendi `svc/<paket>.rs` dosyasına `impl Services { … }` yazar.

use crate::host::SlintHost;
use crate::App;
use slint::Weak;
use std::sync::Arc;
use west_core::host::AppHandle;
use west_core::paths::Paths;
use west_core::state::AppState;

mod accounts;
mod ashi;
mod browse;
mod content;
mod core;
mod deeplink;
mod detail;
pub use detail::{Edits, Loaded};
pub use browse::{InstallOutcome, Pending};
mod gallery;
mod home;
mod instance;
mod news;
mod onboarding;
mod photo;
mod servers;
mod share;
mod settings;
mod skinedit;
mod skins;
mod update;

#[derive(Clone)]
pub struct Services {
    pub(crate) state: &'static AppState,
    pub(crate) app: AppHandle,
    pub(crate) rt: tokio::runtime::Handle,
    pub(crate) ui: Weak<App>,
}

impl Services {
    pub fn start(ui: Weak<App>, rt: tokio::runtime::Handle) -> Self {
        let paths = Paths::new(Paths::default_root());
        let _ = paths.ensure();
        let state: &'static AppState = Box::leak(Box::new(AppState::new(paths)));
        crate::host::set_state(state);
        let app = AppHandle::new(Arc::new(SlintHost { state, ui: ui.clone() }));
        Self { state, app, rt, ui }
    }
}
