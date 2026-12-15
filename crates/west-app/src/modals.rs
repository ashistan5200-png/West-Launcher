//! Modallar: yeni instance, Çöp Kutusu, başka launcher'dan aktarma

use crate::i18n::{tr, trf};
use crate::{host::Services, App, ListRow};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::sync::Mutex;
use west_core::importer::Found;

static FOUND: Mutex<Vec<Found>> = Mutex::new(Vec::new());

fn color(seed: &str) -> slint::Color {
    crate::data::hsl((crate::data::hash(seed) % 360) as f32, 0.5, 0.42)
}

fn letter(s: &str) -> slint::SharedString {
    s.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into()
}

pub fn set_rows(app: &App, rows: Vec<ListRow>) {
    app.set_modal_rows(ModelRc::new(VecModel::from(rows)));
}

pub fn wire(app: &App, svc: Option<Services>) {
    let (weak, s) = (app.as_weak(), svc.clone());
    app.on_modal_open(move |m| {
        let Some(a) = weak.upgrade() else { return };
        a.set_modal(m);
        a.set_modal_busy(false);
        a.set_modal_msg("".into());
        set_rows(&a, vec![]);
        if let Some(h) = &s {
            match m {
                1 => {
                    if a.get_new_version().is_empty() {
                        h.latest_release(a.as_weak());
                    }
                }
                2 => h.trash_load(a.as_weak()),
                3 => h.detect(a.as_weak()),
                _ => {}
            }
        }
    });
    let (weak, s) = (app.as_weak(), svc.clone());
    app.on_modal_create(move || {
        let (Some(a), Some(h)) = (weak.upgrade(), s.as_ref()) else { return };
        let name = a.get_new_name().trim().to_string();
        if a.get_modal() == 4 {
            if !name.is_empty() {
                h.join_server(name);
                a.set_new_name("".into());
                a.set_modal(0);
            }
            return;
        }
        if name.is_empty() {
            a.set_modal_msg(crate::i18n::tr("Bir ad yaz.").into());
            return;
        }
        a.set_modal_busy(true);
        a.set_modal_msg("".into());
        h.create_instance(a.as_weak(), name, a.get_new_version().trim().to_string(), a.get_new_loader().to_string());
    });
    let (weak, s) = (app.as_weak(), svc.clone());
    app.on_modal_template(move || {
        let (Some(a), Some(h)) = (weak.upgrade(), s.as_ref()) else { return };
        h.template_pick(&a);
    });
    let (weak, s) = (app.as_weak(), svc.clone());
    app.on_modal_row_act(move |k| {
        let (Some(a), Some(h)) = (weak.upgrade(), s.as_ref()) else { return };
        match a.get_modal() {
            2 => h.trash_restore(a.as_weak(), k.to_string()),
            3 => {
                if let Ok(i) = k.parse::<usize>() {
                    let found = FOUND.lock().unwrap().get(i).cloned();
                    if let Some(f) = found {
                        a.set_modal_msg(trf("{0} aktarılıyor…", &[&f.name]).into());
                        h.import(a.as_weak(), f);
                    }
                }
            }
            _ => {}
        }
    });
    let (weak, s) = (app.as_weak(), svc.clone());
    app.on_modal_row_del(move |k| {
        if let (Some(a), Some(h)) = (weak.upgrade(), s.clone()) {
            let (w, k) = (a.as_weak(), k.to_string());
            crate::ui_util::confirm(&a, &tr("Kalıcı olarak silinsin mi?"), &tr("Paket Çöp Kutusu'ndan silinir ve geri getirilemez."), &tr("Kalıcı sil"), true, move |yes| {
                if let (true, Some(a)) = (yes, w.upgrade()) {
                    h.trash_purge(a.as_weak(), Some(k));
                }
            });
        }
    });
    let (weak, s) = (app.as_weak(), svc.clone());
    app.on_modal_empty(move || {
        if let (Some(a), Some(h)) = (weak.upgrade(), s.clone()) {
            let w = a.as_weak();
            crate::ui_util::confirm(&a, &tr("Çöp Kutusu boşaltılsın mı?"), &tr("Çöp Kutusu'ndaki bütün paketler kalıcı olarak silinir; geri getirilemez."), &tr("Boşalt"), true, move |yes| {
                if let (true, Some(a)) = (yes, w.upgrade()) {
                    h.trash_purge(a.as_weak(), None);
                }
            });
        }
    });
    let (weak, s) = (app.as_weak(), svc);
    app.on_modal_pick(move || {
        if let (Some(a), Some(h)) = (weak.upgrade(), s.clone()) {
            let w = a.as_weak();
            crate::ui_util::pick_file("Modpack", &["mrpack", "zip"], move |file| {
                if let (Some(a), Some(f)) = (w.upgrade(), file) {
                    a.set_modal_msg(crate::i18n::tr("Modpack kuruluyor…").into());
                    h.import_modpack(a.as_weak(), f.display().to_string());
                }
            });
        }
    });
}

pub fn trash_rows(items: Vec<west_core::instance::trash::TrashItem>) -> Vec<ListRow> {
    items
        .into_iter()
        .map(|t| ListRow {
            sub: trf("{0} {1} · {2} gün kaldı", &[&t.loader, &t.mc_version, &t.days_left]).into(),
            color: color(&t.name),
            extra: letter(&t.name),
            title: t.name.into(),
            key: t.key.into(),
        })
        .collect()
}

pub fn found_rows(list: Vec<Found>) -> Vec<ListRow> {
    let rows = list
        .iter()
        .enumerate()
        .map(|(i, f)| ListRow {
            title: f.name.clone().into(),
            sub: trf("{0} · {1} · {2} mod · {3} dünya", &[&f.launcher.label(), &f.mc_version.clone().unwrap_or_default(), &f.mod_count, &f.world_count]).into(),
            key: i.to_string().into(),
            color: color(&f.name),
            extra: letter(&f.name),
        })
        .collect();
    *FOUND.lock().unwrap() = list;
    rows
}

pub fn demo(_app: &App) {}

/// `WEST_MODAL=<n>` ile açık pencere önizlemesi
pub fn shot(app: &App, m: i32) {
    app.set_modal(m);
    app.set_new_version("26.2".into());
    if m >= 2 {
        let r = |t: &str, k: &str| ListRow { title: t.into(), sub: "Fabric 1.21.4 · 12 gün kaldı".into(), key: k.into(), color: crate::data::hsl(200.0, 0.5, 0.42), extra: t.chars().next().unwrap().to_string().into() };
        set_rows(app, vec![r("Eski Survival", "a"), r("Test Paketi", "b")]);
    }
}
