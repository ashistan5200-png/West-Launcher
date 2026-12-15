//! Paket işlemleri (Paket G): yeniden adlandır, klonla, şablon yap, sil, dışa aktar; metin ve seçici pencereleri; kütüphane bağlam menüsü.

use crate::i18n::tr;
use crate::{App, InstDlgState, PickItem, Services};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;

type TextCb = Box<dyn FnOnce(&App, String)>;

/// Seçici penceresinde gösterilen bir satır
#[derive(Clone)]
pub struct Pick {
    pub key: String,
    pub label: String,
    pub sub: String,
}

thread_local! {
    static TEXT_CB: RefCell<Option<TextCb>> = const { RefCell::new(None) };
    static PICK_CB: RefCell<Option<TextCb>> = const { RefCell::new(None) };
    static PICK_ALL: RefCell<Vec<Pick>> = const { RefCell::new(Vec::new()) };
}

const PICK_SHOW: usize = 400;

fn dlg(app: &App) -> InstDlgState<'_> {
    app.global::<InstDlgState>()
}

/// Tek satırlık metin penceresi; boş metin kabul edilmez
pub fn ask_text(app: &App, title: &str, hint: &str, label: &str, initial: &str, done: impl FnOnce(&App, String) + 'static) {
    TEXT_CB.with(|c| *c.borrow_mut() = Some(Box::new(done)));
    let d = dlg(app);
    d.set_mode(1);
    d.set_title(title.into());
    d.set_hint(hint.into());
    d.set_label(label.into());
    d.set_text(initial.into());
    d.set_msg("".into());
    d.set_open(true);
}

/// Seçici pencereyi "yükleniyor" durumunda açar; liste gelince `fill_pick` çağrılır
pub fn open_pick_loading(app: &App, title: &str, done: impl FnOnce(&App, String) + 'static) {
    PICK_CB.with(|c| *c.borrow_mut() = Some(Box::new(done)));
    PICK_ALL.with(|p| p.borrow_mut().clear());
    let d = dlg(app);
    d.set_mode(2);
    d.set_title(title.into());
    d.set_query("".into());
    d.set_busy(true);
    d.set_items(ModelRc::new(VecModel::from(Vec::<PickItem>::new())));
    d.set_open(true);
}

fn show_pick(app: &App, q: &str) {
    let q = q.to_lowercase();
    let items: Vec<PickItem> = PICK_ALL.with(|p| {
        p.borrow()
            .iter()
            .filter(|i| q.is_empty() || i.label.to_lowercase().contains(&q) || i.sub.to_lowercase().contains(&q))
            .take(PICK_SHOW)
            .map(|i| PickItem { key: i.key.clone().into(), label: i.label.clone().into(), sub: i.sub.clone().into() })
            .collect()
    });
    dlg(app).set_items(ModelRc::new(VecModel::from(items)));
}

pub fn fill_pick(app: &App, items: Vec<Pick>) {
    if !dlg(app).get_open() || dlg(app).get_mode() != 2 {
        return;
    }
    PICK_ALL.with(|p| *p.borrow_mut() = items);
    dlg(app).set_busy(false);
    let q = dlg(app).get_query().to_string();
    show_pick(app, &q);
}

pub fn close_pick(app: &App) {
    PICK_CB.with(|c| c.borrow_mut().take());
    dlg(app).set_open(false);
}

/// Kütüphane menüsü ve paket sayfasındaki işlemler (klon, ad, şablon, sil, onar, dışa aktar, kısayol, klasör)
pub fn do_action(app: &App, sv: &Services, action: &str, id: &str) {
    let id = id.to_string();
    let name = app
        .get_lib_items()
        .iter()
        .chain(app.get_instances().iter())
        .find(|i| i.id == id.as_str())
        .map(|i| i.name.to_string())
        .unwrap_or_else(|| app.get_det_inst().name.to_string());
    let sv = sv.clone();
    match action {
        "play" => app.invoke_play(id.into()),
        "open" => app.invoke_open_instance(id.into()),
        "folder" => sv.open_rel(id, String::new()),
        "clone" => ask_text(app, &tr("Klonla"), &tr("Kopyanın adı (dünyalar dahil kopyalanır)"), &tr("Klonla"), &format!("{name} (kopya)"), move |_a, n| sv.instance_clone(id, n)),
        "rename" => ask_text(app, &tr("Yeniden adlandır"), &tr("Yeni ad"), &tr("Kaydet"), &name, move |_a, n| sv.instance_rename(id, n)),
        "template" => ask_text(app, &tr("Şablon yap"), &tr("Şablonun adı; yeni paketler bundan oluşturulabilir"), &tr("Oluştur"), &format!("{name} şablonu"), move |_a, n| sv.instance_template(id, n)),
        "delete" => {
            if crate::host::running_ids().contains(&id) {
                return crate::ui_util::toast(app, "info", &tr("Çalışan bir paket silinemez; önce oyunu kapat"));
            }
            crate::ui_util::confirm(app, &tr("Paket silinsin mi?"), &tr("Çöp Kutusu'na taşınır, daha sonra geri yükleyebilirsin."), &tr("Sil"), true, move |yes| {
                if yes {
                    sv.instance_delete(id);
                }
            });
        }
        "repair" => {
            crate::ui_util::toast(app, "info", &tr("Onarılıyor…"));
            sv.instance_repair(id);
        }
        "shortcut" => sv.instance_shortcut(id),
        "export" => {
            let file = format!("{}.mrpack", name.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_"));
            crate::ui_util::save_file(&file, "Modrinth paketi", &["mrpack"], move |p| {
                if let Some(p) = p {
                    sv.instance_export(id, p.display().to_string());
                }
            });
            crate::ui_util::toast(app, "info", &tr("Dışa aktarılacak yeri seç"));
        }
        _ => {}
    }
}

pub fn wire(app: &App, svc: Option<Services>) {
    let d = app.global::<InstDlgState>();
    let weak = app.as_weak();
    d.on_submit(move |text| {
        let Some(a) = weak.upgrade() else { return };
        let t = text.trim().to_string();
        if t.is_empty() {
            dlg(&a).set_msg(tr("Ad boş olamaz").into());
            return;
        }
        dlg(&a).set_open(false);
        if let Some(cb) = TEXT_CB.with(|c| c.borrow_mut().take()) {
            cb(&a, t);
        }
    });
    let weak = app.as_weak();
    d.on_picked(move |key| {
        let Some(a) = weak.upgrade() else { return };
        dlg(&a).set_open(false);
        if let Some(cb) = PICK_CB.with(|c| c.borrow_mut().take()) {
            cb(&a, key.to_string());
        }
    });
    let weak = app.as_weak();
    d.on_query_edited(move |q| {
        if let Some(a) = weak.upgrade() {
            show_pick(&a, &q);
        }
    });
    d.on_cancelled(|| {
        TEXT_CB.with(|c| c.borrow_mut().take());
        PICK_CB.with(|c| c.borrow_mut().take());
    });
    let weak = app.as_weak();
    d.on_menu_action(move |action, id| {
        if let (Some(a), Some(sv)) = (weak.upgrade(), svc.as_ref()) {
            do_action(&a, sv, &action, &id);
        }
    });
}

pub fn demo(_app: &App) {}

/// `WEST_OVERLAY=libmenu` (bağlam menüsü), `rename` (metin penceresi), `pickver` (sürüm seçici) önizlemeleri
pub fn shot(app: &App, overlay: &str) {
    match overlay {
        "libmenu" => dlg(app).invoke_show_menu("a".into(), false, 520.0, 300.0),
        "rename" => ask_text(app, &tr("Yeniden adlandır"), &tr("Yeni ad"), &tr("Kaydet"), "Hayatta Kalma", |_, _| {}),
        "pickver" => {
            open_pick_loading(app, &tr("Minecraft sürümü"), |_, _| {});
            let v = ["1.21.11", "1.21.10", "1.21.9", "1.21.8", "1.21.7", "1.21.4", "1.20.6", "1.20.1"];
            fill_pick(app, v.iter().map(|x| Pick { key: x.to_string(), label: x.to_string(), sub: "2026-11-18".into() }).collect());
        }
        _ => {}
    }
}
