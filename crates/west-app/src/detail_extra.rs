//! Paket sayfasının ek sekmeleri (Paylaş, oyun modları, bulut yedeği, JVM önizlemesi).
//! Çekirdek çağrıları `svc/share.rs` içindedir; burası arayüz durumunu doldurur ve düğmeleri bağlar.

use crate::detail::{cur_id, model, st};
use crate::i18n::{tr, trf};
use crate::{App, CloudRow, ModeRow, PickItem, Services};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use west_core::cloudbackup::CloudList;
use west_core::instance::modes::Modes;
use west_core::packsync::SyncStatus;

/// .mrpack'e eklenebilecek yollar
const EXTRA_CANDIDATES: &[(&str, &str)] = &[
    ("config", "Mod ayarları (config)"),
    ("options.txt", "Oyun ayarları (options.txt)"),
    ("defaultconfigs", "Varsayılan ayarlar (defaultconfigs)"),
    ("kubejs", "KubeJS betikleri"),
    ("servers.dat", "Sunucu listesi"),
];

thread_local! {
    static MODES: RefCell<Modes> = RefCell::new(Modes::default());
    static CLOUD: RefCell<Option<CloudList>> = const { RefCell::new(None) };
    static EXTRAS: RefCell<Vec<(String, bool)>> = const { RefCell::new(Vec::new()) };
}

fn pk(key: &str, label: &str, sub: &str) -> PickItem {
    PickItem { key: key.into(), label: label.into(), sub: sub.into() }
}

/// Başka bir pakete geçilince paylaşım durumunu sıfırla
pub fn reset(app: &App) {
    let s = st(app);
    s.set_modes(model(vec![]));
    s.set_sync_role("".into());
    s.set_sync_code("".into());
    s.set_sync_note("".into());
    s.set_sync_update(false);
    s.set_mr_result("".into());
    s.set_west_in(false);
    s.set_cloud(model(vec![]));
    s.set_cloud_usage("".into());
    s.set_jvm_reason("".into());
    s.set_jvm_preview("".into());
    MODES.with(|m| *m.borrow_mut() = Modes::default());
    CLOUD.with(|c| *c.borrow_mut() = None);
}

/// Sayfa açılırken: modlar, senkron durumu, bulut, JVM önizlemesi, .mrpack ekleri
pub fn on_open(sv: &Services, id: &str) {
    sv.modes_reload(id.to_string());
    sv.sync_status(id.to_string());
    sv.cloud_load(id.to_string());
    sv.jvm_preview(id.to_string());
    let ui = sv.ui.clone();
    let id2 = id.to_string();
    sv.run(
        {
            let id = id.to_string();
            move |state| west_core::commands::content::list_files(state, id, String::new()).map(|v| v.into_iter().map(|e| e.name).collect::<Vec<_>>()).unwrap_or_default()
        },
        move |a, names| {
            let _ = &ui;
            if cur_id(a) != id2 {
                return;
            }
            EXTRAS.with(|e| {
                *e.borrow_mut() = EXTRA_CANDIDATES.iter().filter(|(p, _)| names.iter().any(|n| n == p)).map(|(p, _)| (p.to_string(), *p == "config")).collect();
            });
            render_extras(a);
        },
    );
}

fn render_extras(app: &App) {
    let rows: Vec<PickItem> = EXTRAS.with(|e| {
        e.borrow()
            .iter()
            .map(|(p, on)| {
                let label = EXTRA_CANDIDATES.iter().find(|(k, _)| k == p).map(|(_, l)| tr(l)).unwrap_or_else(|| p.clone());
                pk(p, &label, if *on { "1" } else { "" })
            })
            .collect()
    });
    st(app).set_mr_extras(model(rows));
}

pub fn report(app: &App, r: Result<String, String>) {
    match r {
        Ok(m) => crate::ui_util::toast(app, "ok", &m),
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

// ───────────── oyun modları ─────────────

pub fn apply_modes(app: &App, id: &str, m: Modes) {
    if cur_id(app) != id {
        return;
    }
    let rows: Vec<ModeRow> = m
        .modes
        .iter()
        .map(|x| ModeRow {
            id: x.id.clone().into(),
            name: x.name.clone().into(),
            sub: trf("{0} açık, {1} kapalı", &[&x.enabled.len(), &x.disabled.len()]).into(),
            on: m.active.as_deref() == Some(x.id.as_str()),
            keys: x.has_options,
        })
        .collect();
    st(app).set_modes(model(rows));
    MODES.with(|c| *c.borrow_mut() = m);
}

pub fn reload_modes(app: &App, id: &str) {
    if cur_id(app) == id {
        if let Some(sv) = crate::detail::svc_of(app) {
            sv.modes_reload(id.to_string());
        }
    }
}

fn mode_of(id: &str) -> Option<west_core::instance::modes::GameMode> {
    MODES.with(|m| m.borrow().modes.iter().find(|x| x.id == id).cloned())
}

fn mode_menu(app: &App, sv: &Services, mode_id: String) {
    let Some(m) = mode_of(&mode_id) else { return };
    let (weak, sv, id) = (app.as_weak(), sv.clone(), cur_id(app));
    crate::instance_ops::open_pick_loading(app, &m.name, move |_a, key| {
        let Some(a) = weak.upgrade() else { return };
        let Some(m) = mode_of(&mode_id) else { return };
        match key.as_str() {
            "update" => {
                let (sv, id, mode_id) = (sv.clone(), id.clone(), mode_id.clone());
                crate::ui_util::confirm(&a, &tr("Mod güncellensin mi?"), &trf("\"{0}\" şu anki açık/kapalı içeriklerle güncellenir.", &[&m.name]), &tr("Güncelle"), false, move |yes| {
                    if yes {
                        sv.mode_save(id, Some(mode_id), m.name, m.icon, m.has_options);
                    }
                });
            }
            "rename" => {
                let (sv, id, mode_id, icon) = (sv.clone(), id.clone(), mode_id.clone(), m.icon.clone());
                crate::instance_ops::ask_text(&a, &tr("Modu yeniden adlandır"), &tr("Yeni ad"), &tr("Kaydet"), &m.name, move |_a, n| sv.mode_rename(id, mode_id, n, icon));
            }
            "share" => sv.mode_export(id.clone(), mode_id.clone()),
            "delete" => {
                let (sv, id, mode_id) = (sv.clone(), id.clone(), mode_id.clone());
                crate::ui_util::confirm(&a, &tr("Mod silinsin mi?"), &tr("Modların ve dosyaların silinmez; yalnızca bu kayıt kaldırılır."), &tr("Sil"), true, move |yes| {
                    if yes {
                        sv.mode_delete(id, mode_id);
                    }
                });
            }
            _ => {}
        }
    });
    crate::instance_ops::fill_pick(
        app,
        vec![
            crate::instance_ops::Pick { key: "update".into(), label: tr("Şu anki düzenle güncelle"), sub: String::new() },
            crate::instance_ops::Pick { key: "rename".into(), label: tr("Adını değiştir"), sub: String::new() },
            crate::instance_ops::Pick { key: "share".into(), label: tr("Paylaşım kodunu kopyala"), sub: String::new() },
            crate::instance_ops::Pick { key: "delete".into(), label: tr("Sil"), sub: String::new() },
        ],
    );
}

// ───────────── senkron ─────────────

pub fn apply_sync(app: &App, id: &str, status: Option<SyncStatus>) {
    if cur_id(app) != id {
        return;
    }
    let s = st(app);
    match status.as_ref().and_then(|x| x.link.as_ref()) {
        Some(l) => {
            s.set_sync_role(l.role.clone().into());
            s.set_sync_code(l.code.clone().into());
            let upd = status.as_ref().map(|x| x.has_update).unwrap_or(false);
            s.set_sync_update(upd);
            let note = if l.role == "owner" {
                trf("Son yayın: {0}. Mod ekleyip çıkardıktan sonra \"Güncelle\"ye bas; arkadaşların değişikliği görür.", &[&sync_when(&l.updated_at)])
            } else if upd {
                trf("Bu paket \"{0}\" koduyla bir arkadaşının paketine bağlı. Yeni bir liste yayınlandı.", &[&l.code])
            } else {
                trf("Bu paket \"{0}\" koduyla bir arkadaşının paketine bağlı. Güncel.", &[&l.code])
            };
            s.set_sync_note(note.into());
        }
        None => {
            s.set_sync_role("".into());
            s.set_sync_code("".into());
            s.set_sync_update(false);
        }
    }
}

fn sync_when(iso: &str) -> String {
    chrono::DateTime::parse_from_rfc3339(iso).map(|d| crate::data::relative(Some(d.with_timezone(&chrono::Utc)))).unwrap_or_else(|_| "—".into())
}

pub fn sync_busy(app: &App, b: bool) {
    st(app).set_sync_busy(b);
}

pub fn reload_sync(app: &App, id: &str) {
    if cur_id(app) == id {
        if let Some(sv) = crate::detail::svc_of(app) {
            sv.sync_status(id.to_string());
        }
    }
}

// ───────────── .mrpack ve davet bağlantısı ─────────────

pub fn after_mrpack(app: &App, r: Result<(String, usize, usize), String>) {
    let s = st(app);
    s.set_mr_busy(false);
    match r {
        Ok((path, linked, embedded)) => {
            s.set_mr_result(trf("Hazır: {0} dosya bağlantıyla, {1} dosya pakete gömülü.", &[&linked, &embedded]).into());
            crate::platform::reveal(std::path::Path::new(&path));
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

pub fn after_invite(app: &App, r: Result<String, String>) {
    st(app).set_link_busy(false);
    match r {
        Ok(code) => {
            let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(format!("westclient://katil/{code}")));
            crate::ui_util::toast(app, "ok", &tr("Davet bağlantısı kopyalandı"));
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

// ───────────── bulut yedeği ─────────────

pub fn apply_cloud(app: &App, id: &str, r: Option<Result<CloudList, String>>) {
    if cur_id(app) != id {
        return;
    }
    let s = st(app);
    match r {
        Some(Ok(list)) => {
            s.set_west_in(true);
            CLOUD.with(|c| *c.borrow_mut() = Some(list));
            render_cloud(app);
        }
        Some(Err(_)) | None => {
            s.set_west_in(false);
            s.set_cloud(model(vec![]));
            CLOUD.with(|c| *c.borrow_mut() = None);
        }
    }
}

/// Dünya listesi ya da bulut listesi değişince satırları yeniden kur
pub fn render_cloud(app: &App) {
    let s = st(app);
    if !s.get_west_in() {
        return;
    }
    let id = cur_id(app);
    let Some((items, used, limit)) = CLOUD.with(|c| c.borrow().as_ref().map(|l| (l.items.clone(), l.used, l.limit))) else { return };
    let mine: Vec<_> = items.iter().filter(|i| i.instance_key == id).collect();
    let when = |t: &str| sync_when(t);
    let mut rows = Vec::new();
    let pack = mine.iter().find(|i| i.kind == "instance");
    rows.push(CloudRow {
        key: "pack".into(),
        title: tr("Paket (mod listesi ve ayarlar)").into(),
        sub: pack.map(|p| trf("Son yedek {0} · {1}", &[&when(&p.updated_at), &crate::detail::size(p.size)])).unwrap_or_else(|| tr("Henüz yedeklenmedi")).into(),
        ok: pack.is_some(),
    });
    for w in s.get_worlds().iter() {
        let it = mine.iter().find(|i| i.kind == "world" && i.world.as_deref() == Some(w.folder.as_str()));
        rows.push(CloudRow {
            key: w.folder.clone(),
            title: w.folder.clone(),
            sub: it.map(|p| trf("Son yedek {0} · {1}", &[&when(&p.updated_at), &crate::detail::size(p.size)]).into()).unwrap_or(w.sub.clone()),
            ok: it.is_some(),
        });
    }
    s.set_cloud(model(rows));
    s.set_cloud_usage(trf("{0} / {1} kullanılıyor", &[&crate::detail::size(used), &crate::detail::size(limit)]).into());
}

pub fn cloud_busy(app: &App, key: &str) {
    st(app).set_cloud_busy(key.into());
}

// ───────────── JVM önizlemesi ─────────────

pub fn apply_jvm(app: &App, id: &str, r: Result<(String, Vec<String>), String>) {
    if cur_id(app) != id {
        return;
    }
    let s = st(app);
    match r {
        Ok((reason, flags)) => {
            s.set_jvm_reason(reason.into());
            s.set_jvm_preview(flags.join(" ").into());
        }
        Err(e) => {
            s.set_jvm_reason(e.into());
            s.set_jvm_preview("".into());
        }
    }
}

// ───────────── düğmeler ─────────────

macro_rules! on {
    ($app:expr, $svc:expr, $reg:ident, |$a:ident, $s:ident $(, $arg:ident)*| $body:block) => {{
        let (weak, sv) = ($app.as_weak(), $svc.clone());
        $app.global::<crate::DetailState>().$reg(move |$($arg),*| {
            if let (Some($a), Some($s)) = (weak.upgrade(), sv.as_ref()) {
                let _ = &$a;
                $body
            }
        });
    }};
}

pub fn wire(app: &App, svc: Option<Services>) {
    on!(app, svc, on_mode_apply, |a, sv, m| {
        sv.mode_apply(cur_id(&a), m.to_string());
    });
    on!(app, svc, on_mode_menu, |a, sv, m| {
        mode_menu(&a, sv, m.to_string());
    });
    on!(app, svc, on_mode_new, |a, sv| {
        let (sv, id) = (sv.clone(), cur_id(&a));
        crate::instance_ops::ask_text(&a, &tr("Yeni oyun modu"), &tr("Şu an açık olan içerikler ve oyun ayarları bu moda kaydedilir. Önce modları istediğin gibi aç kapat."), &tr("Oluştur"), &tr("Build Modu"), move |_a, n| sv.mode_save(id, None, n, "🎮".into(), true));
    });
    on!(app, svc, on_mode_import, |a, sv| {
        let code = arboard::Clipboard::new().and_then(|mut c| c.get_text()).unwrap_or_default().trim().to_string();
        if !code.starts_with("WEST-SET:") {
            return crate::ui_util::toast(&a, "info", &tr("Panoda set kodu yok. Önce \"WEST-SET:…\" kodunu kopyala."));
        }
        sv.mode_import(cur_id(&a), code);
    });
    on!(app, svc, on_sync_act, |a, sv, act| {
        let id = cur_id(&a);
        match act.as_str() {
            "publish" | "update" => {
                st(&a).set_sync_busy(true);
                sv.sync_publish(id);
            }
            "pull" => {
                st(&a).set_sync_busy(true);
                sv.sync_pull(id);
            }
            "copy" => {
                let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(st(&a).get_sync_code().to_string()));
                crate::ui_util::toast(&a, "ok", &tr("Kod kopyalandı"));
            }
            "stop" | "unlink" => {
                let sv = sv.clone();
                crate::ui_util::confirm(&a, &tr("Senkron durdurulsun mu?"), &tr("Arkadaşların bu paketten güncelleme almaz."), &tr("Durdur"), false, move |yes| {
                    if yes {
                        sv.sync_unlink(id);
                    }
                });
            }
            _ => {}
        }
    });
    on!(app, svc, on_mr_toggle, |a, _sv, key| {
        EXTRAS.with(|e| {
            if let Some(x) = e.borrow_mut().iter_mut().find(|x| x.0 == key.as_str()) {
                x.1 = !x.1;
            }
        });
        render_extras(&a);
    });
    on!(app, svc, on_mr_export, |a, sv| {
        let (sv, id) = (sv.clone(), cur_id(&a));
        let s = st(&a);
        let version = s.get_mr_version().trim().to_string();
        let name = a.get_det_inst().name.to_string().replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "");
        let extras: Vec<String> = EXTRAS.with(|e| e.borrow().iter().filter(|x| x.1).map(|x| x.0.clone()).collect());
        let weak = a.as_weak();
        crate::ui_util::save_file(&format!("{name}-{version}.mrpack"), "Modrinth modpack", &["mrpack"], move |p| {
            if let Some(p) = p {
                let dest = p.display().to_string();
                let _ = weak.upgrade_in_event_loop(move |a| {
                    st(&a).set_mr_busy(true);
                    st(&a).set_mr_result("".into());
                    sv.mrpack_export(id, dest, version, extras);
                });
            }
        });
    });
    on!(app, svc, on_invite_link, |a, sv| {
        st(&a).set_link_busy(true);
        sv.invite_link(cur_id(&a));
    });
    on!(app, svc, on_cloud_backup, |a, sv, key| {
        st(&a).set_cloud_busy(key.clone());
        sv.cloud_backup(cur_id(&a), key.to_string());
    });
    on!(app, svc, on_java_install, |a, sv| {
        crate::ui_util::toast(&a, "info", &tr("Java indiriliyor…"));
        sv.java_install(st(&a).get_set_mc().to_string());
    });
    on!(app, svc, on_copy_options, |a, sv| {
        let (sv, id) = (sv.clone(), cur_id(&a));
        crate::ui_util::confirm(&a, &tr("Oyun ayarları kopyalansın mı?"), &tr("Bu paketin seçili ayar gruplarını diğer paketlere yazar. Açık oyunlar atlanır."), &tr("Kopyala"), false, move |yes| {
            if yes {
                sv.share_options(id);
            }
        });
    });
}
