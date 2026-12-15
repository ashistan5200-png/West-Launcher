//! Services (detail, paylaşım): oyun modları, senkron, .mrpack, bulut yedeği, JVM önizlemesi.

use super::Services;
use crate::i18n::{tr, trf};
use crate::App;
use slint::ComponentHandle;
use west_core::instance::modes::Modes;

/// Minecraft sürümüne göre gereken Java sürümü (sınıfta kullanılan kural: 1.20.5+ → 21, 1.17+ → 17, öncesi 8)
pub fn java_major(mc: &str) -> u32 {
    let mut it = mc.split('.').map(|n| n.parse::<u32>().unwrap_or(0));
    let (major, minor, patch) = (it.next().unwrap_or(1), it.next().unwrap_or(0), it.next().unwrap_or(0));
    if major > 1 || minor > 20 || (minor == 20 && patch >= 5) {
        21
    } else if minor >= 17 {
        17
    } else {
        8
    }
}

impl Services {
    pub fn modes_reload(&self, id: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::instance::list_modes(state, id)
            },
            move |a, m: Modes| crate::detail_extra::apply_modes(a, &id, m),
        );
    }

    pub fn mode_apply(&self, id: String, mode: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::instance::apply_mode(state, id, mode).map_err(|e| e.to_string())
            },
            move |a, r| {
                crate::detail_extra::report(a, r.map(|r| trf("Mod etkin: {0} içerik açık, {1} kapalı", &[&r.enabled, &r.disabled])));
                crate::detail_extra::reload_modes(a, &id);
                crate::detail::reload_content(a, &id);
            },
        );
    }

    pub fn mode_save(&self, id: String, mode: Option<String>, name: String, icon: String, options: bool) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::instance::save_mode(state, id, mode, name, icon, options).map(|m| m.name).map_err(|e| e.to_string())
            },
            move |a, r| {
                crate::detail_extra::report(a, r.map(|n| trf("\"{0}\" kaydedildi", &[&n])));
                crate::detail_extra::reload_modes(a, &id);
            },
        );
    }

    pub fn mode_rename(&self, id: String, mode: String, name: String, icon: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::instance::rename_mode(state, id, mode, name, icon).map_err(|e| e.to_string())
            },
            move |a, r| {
                crate::detail_extra::report(a, r.map(|_| tr("Mod güncellendi")));
                crate::detail_extra::reload_modes(a, &id);
            },
        );
    }

    pub fn mode_delete(&self, id: String, mode: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::instance::delete_mode(state, id, mode).map_err(|e| e.to_string())
            },
            move |a, r| {
                crate::detail_extra::report(a, r.map(|_| tr("Mod silindi")));
                crate::detail_extra::reload_modes(a, &id);
            },
        );
    }

    /// Setin paylaşım kodunu panoya kopyalar
    pub fn mode_export(&self, id: String, mode: String) {
        self.run(
            move |state| west_core::livemods::sets_export(state, id, mode).map_err(|e| e.to_string()),
            |a, r| match r {
                Ok(v) => {
                    let code = v["code"].as_str().unwrap_or_default().to_string();
                    let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(code));
                    let skipped = v["skipped"].as_u64().unwrap_or(0);
                    let msg = if skipped > 0 { trf("Kod kopyalandı. {0} dosya Modrinth'te olmadığı için dışarıda kaldı.", &[&skipped]) } else { tr("Set kodu kopyalandı; arkadaşına yapıştır.") };
                    crate::ui_util::toast(a, "ok", &msg);
                }
                Err(e) => crate::ui_util::toast(a, "error", &e),
            },
        );
    }

    pub fn mode_import(&self, id: String, code: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::livemods::sets_import(state, id, code).await.map_err(|e| e.to_string()) }
            },
            move |a, r| {
                crate::detail_extra::report(a, r.map(|r| trf("\"{0}\" eklendi, {1} içerik kuruldu", &[&r.name, &r.installed])));
                crate::detail_extra::reload_modes(a, &id);
                crate::detail::reload_content(a, &id);
            },
        );
    }

    // ───── senkron ─────

    pub fn sync_status(&self, id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::features::pack_sync_status(state, id).await.map_err(|e| e.to_string()) }
            },
            move |a, r| crate::detail_extra::apply_sync(a, &id, r.ok()),
        );
    }

    pub fn sync_publish(&self, id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::features::pack_sync_publish(state, id).await.map_err(|e| e.to_string()) }
            },
            move |a, r| {
                crate::detail_extra::sync_busy(a, false);
                crate::detail_extra::report(a, r.map(|c| trf("Paylaşıldı. Kod: {0}", &[&c])));
                crate::detail_extra::reload_sync(a, &id);
            },
        );
    }

    pub fn sync_pull(&self, id: String) {
        self.arun(
            {
                let id = id.clone();
                move |state, _| async move { west_core::commands::features::pack_sync_pull(state, id).await.map_err(|e| e.to_string()) }
            },
            move |a, r| {
                crate::detail_extra::sync_busy(a, false);
                crate::detail_extra::report(a, r.map(|r| trf("Güncellendi: {0} yeni içerik", &[&r.installed])));
                crate::detail_extra::reload_sync(a, &id);
                crate::detail::reload_content(a, &id);
            },
        );
    }

    pub fn sync_unlink(&self, id: String) {
        self.run(
            {
                let id = id.clone();
                move |state| west_core::commands::features::pack_sync_unlink(state, id).map_err(|e| e.to_string())
            },
            move |a, r| {
                crate::detail_extra::report(a, r.map(|_| tr("Senkron durduruldu")));
                crate::detail_extra::reload_sync(a, &id);
            },
        );
    }

    // ───── .mrpack ve davet ─────

    pub fn mrpack_export(&self, id: String, dest: String, version: String, extras: Vec<String>) {
        self.arun(
            move |state, _| async move { west_core::commands::content::export_mrpack(state, id, dest, version, extras).await.map_err(|e| e.to_string()) },
            |a, r| crate::detail_extra::after_mrpack(a, r.map(|r| (r.path, r.linked, r.embedded))),
        );
    }

    pub fn invite_link(&self, id: String) {
        self.arun(
            move |state, _| async move { west_core::invite::ensure(state, &id, None).await.map_err(|e| e.to_string()) },
            |a, r| crate::detail_extra::after_invite(a, r),
        );
    }

    // ───── şablondan oluştur ─────

    /// Şablon paketlerini listeler; biri seçilince ad sorar ve yeni paketi oluşturur
    pub fn template_pick(&self, app: &App) {
        let sv = self.clone();
        let weak = app.as_weak();
        crate::instance_ops::open_pick_loading(app, &tr("Şablon seç"), move |_a, tpl| {
            let Some(a) = weak.upgrade() else { return };
            a.set_modal(0);
            let sv = sv.clone();
            crate::instance_ops::ask_text(&a, &tr("Şablondan oluştur"), &tr("Yeni paketin adı"), &tr("Oluştur"), "", move |_a, name| sv.instance_from_template(tpl, name));
        });
        self.run(
            |state| west_core::commands::instance::list_instances(state).unwrap_or_default().into_iter().filter(|i| i.is_template).collect::<Vec<_>>(),
            |a, list| {
                if list.is_empty() {
                    crate::instance_ops::close_pick(a);
                    crate::ui_util::toast(a, "info", &tr("Henüz şablon yok. Bir paketin Genel sekmesinden \"Şablon yap\"a bas."));
                    return;
                }
                crate::instance_ops::fill_pick(
                    a,
                    list.into_iter().map(|i| crate::instance_ops::Pick { sub: format!("{} · {}", i.mc_version, crate::data::loader_label(crate::data::loader_key(i.loader.kind))), label: i.name, key: i.id }).collect(),
                );
            },
        );
    }

    pub fn instance_from_template(&self, template: String, name: String) {
        self.run(
            move |state| west_core::commands::instance::create_from_template(state, template, name).map(|i| i.name).map_err(|e| e.to_string()),
            |a, r| {
                crate::detail_extra::report(a, r.map(|n| trf("\"{0}\" oluşturuldu", &[&n])));
                crate::reload(a);
            },
        );
    }

    // ───── bulut ─────

    pub fn cloud_load(&self, id: String) {
        self.arun(
            move |state, _| async move {
                let st = west_core::commands::cloud::west_status(state).await.ok();
                if st.and_then(|s| s.account).is_none() {
                    return None;
                }
                Some(west_core::commands::cloudbackup::cloud_backup_list(state).await.map_err(|e| e.to_string()))
            },
            move |a, r| crate::detail_extra::apply_cloud(a, &id, r),
        );
    }

    pub fn cloud_backup(&self, id: String, key: String) {
        self.arun(
            {
                let (id, key) = (id.clone(), key.clone());
                move |state, _| async move {
                    if key == "pack" {
                        west_core::commands::cloudbackup::cloud_backup_instance(state, id).await.map_err(|e| e.to_string())
                    } else {
                        west_core::commands::cloudbackup::cloud_backup_world(state, id, key).await.map_err(|e| e.to_string())
                    }
                }
            },
            move |a, r| {
                crate::detail_extra::cloud_busy(a, "");
                crate::detail_extra::report(a, r.map(|_| tr("Buluta yedeklendi")));
                if let Some(sv) = crate::detail::svc_of(a) {
                    sv.cloud_load(id);
                }
            },
        );
    }

    // ───── JVM, Java, ortak ayarlar ─────

    pub fn jvm_preview(&self, id: String) {
        self.run(
            {
                let id = id.clone();
                move |state| {
                    let inst = west_core::commands::instance::get_instance(state, id.clone()).map_err(|e| e.to_string())?;
                    west_core::commands::java::preview_jvm(state, id, java_major(&inst.mc_version)).map_err(|e| e.to_string())
                }
            },
            move |a, r| crate::detail_extra::apply_jvm(a, &id, r.map(|p| (p.reason, p.flags))),
        );
    }

    pub fn java_install(&self, mc: String) {
        let major = java_major(&mc);
        self.arun(
            move |state, app| async move { west_core::commands::java::install_java(app, state, major).await.map(|j| (j.major, j.version)).map_err(|e| e.to_string()) },
            |a, r| crate::detail_extra::report(a, r.map(|(m, v)| trf("Java {0} kuruldu ({1})", &[&m, &v]))),
        );
    }

    pub fn share_options(&self, id: String) {
        self.run(
            move |state| {
                let groups = state.settings.read().shared_options.clone();
                if groups.is_empty() {
                    return Err(tr("Önce Ayarlar > Oyun'dan ortak ayar gruplarını seç"));
                }
                west_core::commands::instance::copy_game_options(state, id, vec![], groups).map_err(|e| e.to_string())
            },
            |a, r| crate::detail_extra::report(a, r.map(|n| trf("{0} pakete uygulandı", &[&n]))),
        );
    }
}
