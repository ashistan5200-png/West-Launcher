//! `westclient://` davetleri ve oyna bağlantıları.
//!
//! Çekirdek bağlantıyı çözer, bekleyen koda yazar ve `west-invite` / `west-play` olayını yollar; burada olay işlenir:
//! davet penceresi açılır (özet + "Kur ve oyna") ya da paket doğrudan başlatılır.

use crate::i18n::tr;
use crate::{App, InviteState, Services};
use slint::{ComponentHandle, Model};
use std::cell::RefCell;
use west_core::invite::InviteInfo;

thread_local! {
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
}

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc.clone());
    let st = app.global::<InviteState>();
    let weak = app.as_weak();
    let s = svc.clone();
    st.on_install(move || {
        let (Some(a), Some(s)) = (weak.upgrade(), &s) else { return };
        let st = a.global::<InviteState>();
        st.set_busy(true);
        let server = st.get_server().to_string();
        s.invite_install(st.get_code().to_string(), (!server.is_empty()).then_some(server));
    });
    let weak = app.as_weak();
    st.on_cancel(move || {
        if let Some(a) = weak.upgrade() {
            close(&a);
        }
    });
    // Arayüz kurulmadan önce gelen bağlantılar (olay kaçmış olabilir)
    if let Some(s) = svc {
        let (inv, play) = s.take_pending();
        if let Some(code) = inv {
            open_invite(app, code);
        }
        if let Some(link) = play {
            confirm_play(app, link.id, link.join);
        }
    }
}

pub fn demo(_app: &App) {}

/// `WEST_OVERLAY=invite`: örnek davet özeti ("hata" yazılırsa hata durumu)
pub fn shot(app: &App, overlay: &str) {
    let st = app.global::<InviteState>();
    st.set_open(true);
    if std::env::var("WEST_INVITE").as_deref() == Ok("error") || overlay == "invite-error" {
        show_info(app, Err(tr("Bu davetin süresi dolmuş ya da hiç yok. Arkadaşından oyunu yeniden açmasını iste.")));
        return;
    }
    show_info(
        app,
        Ok(InviteInfo {
            code: "ABCD1234".into(),
            name: "Mavi Vadi Survival".into(),
            mc: "1.21.4".into(),
            loader: "Fabric".into(),
            mods: 24,
            packs: 3,
            server: Some("play.ornek.net".into()),
            installed: None,
        }),
    );
}

/// `west-invite` ve `west-play` olayları
pub fn on_event(app: &App, event: &str, payload: serde_json::Value) {
    match event {
        "west-invite" => {
            if let Some(code) = payload.as_str() {
                // Olay işlendi: aynı kod açılışta ikinci kez alınmasın
                if let Some(s) = svc() {
                    let _ = west_core::commands::invite::take_pending_invite(s.state);
                }
                open_invite(app, code.to_string());
            }
        }
        "west-play" => {
            let id = payload["id"].as_str().unwrap_or_default().to_string();
            let join = payload["join"].as_str().map(str::to_string);
            if let Some(s) = svc() {
                let _ = west_core::commands::invite::take_pending_play(s.state);
                if !id.is_empty() {
                    confirm_play(app, id, join);
                }
            }
        }
        _ => {}
    }
}

/// `westclient://oyna/...` bağlantısı: başlatmadan önce her zaman sorulur; çalışan oyuna dokunulmaz
fn confirm_play(app: &App, id: String, join: Option<String>) {
    let Some(s) = svc() else { return };
    if crate::host::is_running(&id) {
        crate::ui_util::toast(app, "info", &tr("Oyun zaten çalışıyor"));
        return;
    }
    let name = app
        .get_lib_items()
        .iter()
        .chain(app.get_instances().iter())
        .find(|i| i.id == id.as_str())
        .map(|i| i.name.to_string())
        .unwrap_or_else(|| id.clone());
    let join = join.filter(|j| !j.trim().is_empty());
    let body = match &join {
        Some(j) => crate::i18n::trf("{0} oyununu {1} sunucusunda başlat?", &[&name, j]),
        None => crate::i18n::trf("{0} oyununu başlat?", &[&name]),
    };
    crate::ui_util::confirm(app, &tr("Bir bağlantı oyunu başlatmak istiyor"), &body, &tr("Başlat"), false, move |yes| {
        if yes {
            s.launch(id, join);
        }
    });
}

fn svc() -> Option<Services> {
    SVC.with(|s| s.borrow().clone())
}

/// Uygulama içinden gelen `westclient://` bağlantısı (işletim sistemine gitmeden)
pub fn open_internal(url: &str) {
    if let Some(s) = svc() {
        west_core::commands::invite::handle(&s.app, url);
    }
}

fn open_invite(app: &App, code: String) {
    let st = app.global::<InviteState>();
    st.set_code(code.clone().into());
    st.set_error("".into());
    st.set_busy(false);
    st.set_loading(true);
    st.set_open(true);
    if let Some(s) = svc() {
        s.invite_info(code);
    }
}

/// Davet özeti geldi (ya da hata)
pub fn show_info(app: &App, res: Result<InviteInfo, String>) {
    let st = app.global::<InviteState>();
    st.set_loading(false);
    st.set_busy(false);
    match res {
        Ok(i) => {
            st.set_error("".into());
            st.set_code(i.code.into());
            st.set_name(i.name.into());
            st.set_mc(i.mc.into());
            st.set_loader(i.loader.into());
            st.set_mods(i.mods as i32);
            st.set_packs(i.packs as i32);
            st.set_server(i.server.unwrap_or_default().into());
            st.set_installed(i.installed.is_some());
        }
        Err(e) => st.set_error(if e.is_empty() { crate::i18n::tr("Davet açılamadı").into() } else { e.into() }),
    }
}

pub fn close(app: &App) {
    let st = app.global::<InviteState>();
    st.set_open(false);
    st.set_loading(false);
    st.set_busy(false);
    if let Some(s) = svc() {
        let _ = west_core::commands::invite::take_pending_invite(s.state);
    }
}
