//! Services (instance)

use crate::i18n::{tr, trf};
use super::Services;
use crate::App;
use slint::Weak;

impl Services {
    pub fn latest_release(&self, ui: Weak<App>) {
        let state = self.state;
        self.rt.spawn(async move {
            if let Ok(v) = west_core::commands::versions::list_mc_versions(state, false).await {
                if let Some(first) = v.first().map(|m| m.id.clone()) {
                    let _ = ui.upgrade_in_event_loop(move |a| {
                        if a.get_new_version().is_empty() {
                            a.set_new_version(first.into());
                        }
                    });
                }
            }
        });
    }

    pub fn create_instance(&self, ui: Weak<App>, name: String, mc: String, loader: String) {
        use west_core::instance::{Loader, LoaderKind, NewInstance};
        let state = self.state;
        self.rt.spawn(async move {
            let res: Result<(), String> = async {
                let kind = match loader.as_str() {
                    "fabric" => LoaderKind::Fabric,
                    "quilt" => LoaderKind::Quilt,
                    "forge" => LoaderKind::Forge,
                    "neoforge" => LoaderKind::NeoForge,
                    _ => LoaderKind::Vanilla,
                };
                let mc = if mc.is_empty() {
                    west_core::commands::versions::list_mc_versions(state, false).await.map_err(|e| e.to_string())?.first().map(|m| m.id.clone()).ok_or_else(|| tr("Sürüm listesi boş"))?
                } else {
                    mc
                };
                let version = if kind == LoaderKind::Vanilla {
                    None
                } else {
                    let v = west_core::commands::versions::list_loader_versions(state, kind, mc.clone()).await.map_err(|e| e.to_string())?;
                    let pick = v.iter().find(|x| x.stable).or_else(|| v.first()).map(|x| x.version.clone());
                    Some(pick.ok_or_else(|| trf("{0} için bu yükleyici sürümü yok", &[&mc]))?)
                };
                west_core::commands::instance::create_instance(state, NewInstance { name, mc_version: mc, loader: Loader { kind, version }, icon: None, group: None })
                    .map(|_| ())
                    .map_err(|e| e.to_string())
            }
            .await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                a.set_modal_busy(false);
                match res {
                    Ok(()) => {
                        if a.get_modal() == 1 {
                            a.set_modal(0);
                        }
                        a.set_new_name("".into());
                        crate::reload(&a);
                    }
                    Err(e) => a.set_modal_msg(e.into()),
                }
            });
        });
    }

    pub fn trash_load(&self, ui: Weak<App>) {
        let state = self.state;
        self.rt.spawn(async move {
            let items = west_core::commands::instance::list_trash(state).await.unwrap_or_default();
            let rows = crate::modals::trash_rows(items);
            let _ = ui.upgrade_in_event_loop(move |a| crate::modals::set_rows(&a, rows));
        });
    }

    pub fn trash_restore(&self, ui: Weak<App>, key: String) {
        let state = self.state;
        self.rt.spawn(async move {
            let r = west_core::commands::instance::restore_trash(state, key).await;
            let items = west_core::commands::instance::list_trash(state).await.unwrap_or_default();
            let rows = crate::modals::trash_rows(items);
            let _ = ui.upgrade_in_event_loop(move |a| {
                crate::modals::set_rows(&a, rows);
                a.set_modal_msg(match r { Ok(i) => trf("{0} geri yüklendi.", &[&i.name]), Err(e) => e.to_string() }.into());
                crate::reload(&a);
            });
        });
    }

    pub fn trash_purge(&self, ui: Weak<App>, key: Option<String>) {
        let state = self.state;
        self.rt.spawn(async move {
            let _ = west_core::commands::instance::purge_trash(state, key).await;
            let items = west_core::commands::instance::list_trash(state).await.unwrap_or_default();
            let rows = crate::modals::trash_rows(items);
            let _ = ui.upgrade_in_event_loop(move |a| crate::modals::set_rows(&a, rows));
        });
    }

    pub fn detect(&self, ui: Weak<App>) {
        self.rt.spawn(async move {
            let list = west_core::commands::importer::detect_launchers().await;
            let rows = crate::modals::found_rows(list);
            let _ = ui.upgrade_in_event_loop(move |a| crate::modals::set_rows(&a, rows));
        });
    }

    pub fn import(&self, ui: Weak<App>, found: west_core::importer::Found) {
        let (state, app) = (self.state, self.app.clone());
        self.rt.spawn(async move {
            let r = west_core::commands::importer::import_instance(app, state, found, None, true).await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                a.set_modal_msg(match r { Ok(i) => trf("{0} aktarıldı.", &[&i.name]), Err(e) => e.to_string() }.into());
                crate::reload(&a);
            });
        });
    }

    pub fn import_modpack(&self, ui: Weak<App>, path: String) {
        let (state, app) = (self.state, self.app.clone());
        self.rt.spawn(async move {
            let r = west_core::commands::content::import_modpack_file(app, state, path).await;
            let _ = ui.upgrade_in_event_loop(move |a| {
                a.set_modal_msg(match r { Ok(i) => format!("{} kuruldu.", i.name), Err(e) => e.to_string() }.into());
                crate::reload(&a);
            });
        });
    }
}
