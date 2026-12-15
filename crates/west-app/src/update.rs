//! Uygulama içi güncelleme penceresi (Paket B).
//!
//! Çekirdek (`west_core::commands::updater`) durumu `update-status` olayıyla yollar; `host.rs` bunu `on_status`'a iletir.
//! Burada o durum `UpdateState` globaline yazılır: çip, sürüm notları (markdown -> düz paragraflar), indirme çubuğu.
//! Düğmeler `svc/update.rs` içindeki işlere bağlanır.

use crate::i18n::{tr, trf};
use crate::{App, Services, UpdateState};
use serde::Deserialize;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;

thread_local! {
    /// Son bildirilen sürüm (aynı sürüm için bildirim bir kez gösterilir)
    static NOTIFIED: RefCell<String> = const { RefCell::new(String::new()) };
    /// "Sürüm sayfası" düğmesi için
    static PAGE_URL: RefCell<String> = const { RefCell::new(String::new()) };
    /// `open` (Ayarlar'dan) hizmetlere ulaşabilsin diye
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
}

// `UpdateStatus` (west-core) camelCase JSON olarak gelir; yalnızca gereken alanlar okunur
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Status {
    current: String,
    info: Option<Info>,
    downloaded: bool,
    downloading: bool,
    received: u64,
    total: u64,
    error: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct Info {
    version: String,
    title: String,
    notes: String,
    page_url: String,
    size: u64,
}

pub fn wire(app: &App, svc: Option<Services>) {
    let st = app.global::<UpdateState>();
    st.set_current(env!("CARGO_PKG_VERSION").into());
    SVC.with(|s| *s.borrow_mut() = svc.clone());
    let weak = app.as_weak();
    st.on_later(move || {
        if let Some(a) = weak.upgrade() {
            a.global::<UpdateState>().set_open(false);
        }
    });
    let weak = app.as_weak();
    st.on_open_page(move || {
        let url = PAGE_URL.with(|p| p.borrow().clone());
        if !url.is_empty() && weak.upgrade().is_some() {
            crate::platform::open_url(&url);
        }
    });
    let s = svc.clone();
    st.on_check(move || {
        if let Some(s) = &s {
            s.update_check();
        }
    });
    let s = svc.clone();
    st.on_download(move || {
        if let Some(s) = &s {
            s.update_download();
        }
    });
    let s = svc;
    st.on_install(move || {
        if let Some(s) = &s {
            s.update_install();
        }
    });
}

/// `update-status` olayı: durumu arayüze yansıt
pub fn on_status(app: &App, payload: serde_json::Value) {
    let status: Status = serde_json::from_value(payload).unwrap_or_default();
    apply(app, &status);
    // Yeni sürüm ilk kez görüldüğünde kısa bir bildirim; pencereyi kendiliğinden açmayız
    if let Some(info) = &status.info {
        let fresh = NOTIFIED.with(|n| {
            let mut n = n.borrow_mut();
            if *n != info.version {
                *n = info.version.clone();
                true
            } else {
                false
            }
        });
        if fresh {
            crate::ui_util::toast(app, "info", &trf("Yeni sürüm {0} hazır; ayrıntılar için üstteki düğmeye tıkla", &[&info.version]));
        }
    }
}

fn apply(app: &App, s: &Status) {
    let st = app.global::<UpdateState>();
    st.set_checking(false);
    st.set_downloading(s.downloading);
    st.set_downloaded(s.downloaded);
    if !s.current.is_empty() {
        st.set_current(s.current.clone().into());
    }
    st.set_error(s.error.clone().unwrap_or_default().into());
    let total = if s.total > 0 { s.total } else { s.info.as_ref().map(|i| i.size).unwrap_or(0) };
    st.set_progress(if s.downloaded { 1.0 } else if total > 0 { (s.received as f32 / total as f32).clamp(0.0, 1.0) } else { 0.0 });
    st.set_progress_text(progress_text(s.received, total).into());
    match &s.info {
        Some(info) => {
            st.set_available(true);
            st.set_version(info.version.clone().into());
            st.set_title(info.title.clone().into());
            PAGE_URL.with(|p| *p.borrow_mut() = info.page_url.clone());
            set_notes(app, &info.notes);
        }
        None => {
            st.set_available(false);
            st.set_version("".into());
            st.set_title("".into());
            PAGE_URL.with(|p| p.borrow_mut().clear());
            set_notes(app, "");
        }
    }
}

fn progress_text(received: u64, total: u64) -> String {
    let mb = |b: u64| format!("{:.1}", b as f64 / 1_048_576.0);
    if total == 0 {
        return format!("{} MB", mb(received));
    }
    let pct = (received as f64 / total as f64 * 100.0).clamp(0.0, 100.0);
    format!("{} / {} MB (%{:.0})", mb(received), mb(total), pct)
}

/// Pencereyi açar (Ayarlar > Hakkında "Denetle", çip). Açılırken yeniden denetler.
pub fn open(app: &App) {
    let st = app.global::<UpdateState>();
    st.set_open(true);
    if !st.get_available() {
        st.set_checking(true);
        st.set_error("".into());
        match SVC.with(|s| s.borrow().clone()) {
            Some(s) => s.update_check(),
            None => st.set_checking(false), // başsız (--shot) çalıştırmada ağ yok
        }
    }
}

/// Denetim bitti ama olay gelmediyse (ör. ağ hatası) bekleme durumunu bırak
pub fn check_failed(app: &App, msg: &str) {
    let st = app.global::<UpdateState>();
    st.set_checking(false);
    st.set_error(msg.into());
}

pub fn demo(app: &App) {
    let st = app.global::<UpdateState>();
    st.set_current("0.8.2".into());
    apply(app, &Status {
        current: "0.8.2".into(),
        info: Some(Info {
            version: "0.9.0".into(),
            title: "West Client 0.9.0".into(),
            notes: DEMO_NOTES.into(),
            page_url: "https://github.com/ashistan5200-png/West-Launcher/releases".into(),
            size: 48_000_000,
        }),
        ..Default::default()
    });
}

const DEMO_NOTES: &str = "# Yenilikler\n\nWest Client artık tamamen yeni, daha hızlı açılan bir uygulama.\n\n- Skin düzenleyici ve 3B önizleme\n- Ashi yardımcısı ve çökme çözücü\n- WestPhoto ile ekran görüntüsü düzenleme\n- Davet bağlantıları ve tek pencere\n\n## Düzeltmeler\n\n- Uzun açıklamalar artık taşmıyor\n- Küçük kararlılık iyileştirmeleri";

/// `WEST_OVERLAY=update`: `WEST_T=0` yeni sürüm, `1` indiriliyor (%40), `2` indirildi, `3` güncelsin
pub fn shot(app: &App, overlay: &str) {
    if overlay != "update" {
        return;
    }
    let step = std::env::var("WEST_T").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0) as i32;
    demo(app);
    let st = app.global::<UpdateState>();
    match step {
        0 => {}
        1 => apply(app, &Status { current: "0.8.2".into(), downloading: true, received: 19_200_000, total: 48_000_000, info: Some(demo_info()), ..Default::default() }),
        2 => apply(app, &Status { current: "0.8.2".into(), downloaded: true, received: 48_000_000, total: 48_000_000, info: Some(demo_info()), ..Default::default() }),
        3 => apply(app, &Status { current: "0.8.2".into(), ..Default::default() }),
        _ => apply(app, &Status { current: "0.8.2".into(), info: Some(demo_info()), error: Some(tr("Güncelleme indirilemedi: bağlantı kesildi")), ..Default::default() }),
    }
    st.set_open(true);
}

fn demo_info() -> Info {
    Info { version: "0.9.0".into(), title: "West Client 0.9.0".into(), notes: DEMO_NOTES.into(), page_url: String::new(), size: 48_000_000 }
}

// ---------- sürüm notları: markdown -> paragraflar ----------

const NOTE_W: f32 = 484.0; // sürüm notları alanının metin genişliği (Slint'te kart 560 - kenarlar 48 - kaydırma çubuğu 12 - ...)
const GAP: f32 = 8.0;

#[derive(Debug, PartialEq, Clone, Copy)]
enum Kind {
    Para = 0,
    Head = 1,
    Bullet = 2,
}

/// Markdown'ı düz bloklara çevirir. Satır sonları korunur (sürüm notu çoğu zaman düz satırlardır).
fn blocks(md: &str) -> Vec<(Kind, String)> {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};
    let mut out: Vec<(Kind, String)> = Vec::new();
    let mut cur = String::new();
    let mut kind = Kind::Para;
    let mut in_item = false;
    let flush = |out: &mut Vec<(Kind, String)>, cur: &mut String, kind: Kind| {
        let t = cur.trim().to_string();
        if !t.is_empty() {
            out.push((kind, t));
        }
        cur.clear();
    };
    for ev in Parser::new(md.replace("\r\n", "\n").as_str()) {
        match ev {
            Event::Start(Tag::Heading { .. }) => {
                flush(&mut out, &mut cur, kind);
                kind = Kind::Head;
            }
            Event::End(TagEnd::Heading(_)) => {
                flush(&mut out, &mut cur, Kind::Head);
                kind = Kind::Para;
            }
            Event::Start(Tag::Item) => {
                flush(&mut out, &mut cur, kind);
                in_item = true;
                kind = Kind::Bullet;
            }
            Event::End(TagEnd::Item) => {
                flush(&mut out, &mut cur, Kind::Bullet);
                in_item = false;
                kind = Kind::Para;
            }
            Event::Start(Tag::Paragraph) | Event::Start(Tag::CodeBlock(_)) => {
                if !in_item {
                    flush(&mut out, &mut cur, kind);
                }
            }
            Event::End(TagEnd::Paragraph) | Event::End(TagEnd::CodeBlock) => {
                if !in_item {
                    flush(&mut out, &mut cur, Kind::Para);
                } else if !cur.ends_with(' ') {
                    cur.push(' ');
                }
            }
            Event::Text(t) | Event::Code(t) => cur.push_str(&t),
            Event::SoftBreak | Event::HardBreak => cur.push('\n'),
            _ => {}
        }
    }
    flush(&mut out, &mut cur, kind);
    out
}

/// Bir bloğun kaç satıra sığacağının kaba tahmini (ortalama harf genişliği font*0.52)
fn lines_for(text: &str, width: f32, font: f32) -> usize {
    let per = (width / (font * 0.52)).max(8.0) as usize;
    text.split('\n')
        .map(|l| {
            let n = l.chars().count();
            if n == 0 { 1 } else { n.div_ceil(per) }
        })
        .sum::<usize>()
        .max(1)
}

fn set_notes(app: &App, md: &str) {
    let st = app.global::<UpdateState>();
    let list = blocks(md);
    let mut y = 0.0f32;
    let (mut texts, mut kinds, mut ys, mut hs) = (vec![], vec![], vec![], vec![]);
    for (k, t) in &list {
        let (font, lh, w) = match k {
            Kind::Head => (14.5, 22.0, NOTE_W),
            Kind::Bullet => (13.5, 20.0, NOTE_W - 18.0),
            Kind::Para => (13.5, 20.0, NOTE_W),
        };
        let h = lines_for(t, w, font) as f32 * lh + 2.0;
        texts.push(SharedString::from(t.as_str()));
        kinds.push(*k as i32);
        ys.push(y);
        hs.push(h);
        y += h + GAP;
    }
    st.set_notes(ModelRc::new(VecModel::from(texts)));
    st.set_note_kinds(ModelRc::new(VecModel::from(kinds)));
    st.set_note_ys(ModelRc::new(VecModel::from(ys)));
    st.set_note_hs(ModelRc::new(VecModel::from(hs)));
    st.set_notes_height(y.max(0.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_blocks() {
        let b = blocks("# Yenilikler\n\nKısa özet.\n\n- bir\n- iki\n\n## Düzeltmeler\n\nSon satır");
        let kinds: Vec<_> = b.iter().map(|x| x.0).collect();
        assert_eq!(kinds, vec![Kind::Head, Kind::Para, Kind::Bullet, Kind::Bullet, Kind::Head, Kind::Para]);
        assert_eq!(b[2].1, "bir");
    }

    #[test]
    fn plain_commit_message_keeps_lines() {
        let b = blocks("Skin düzenleyici geldi\nAshi yenilendi");
        assert_eq!(b.len(), 1);
        assert_eq!(b[0].1, "Skin düzenleyici geldi\nAshi yenilendi");
    }

    #[test]
    fn empty_notes() {
        assert!(blocks("").is_empty());
        assert!(blocks("\r\n\r\n").is_empty());
    }

    #[test]
    fn line_estimate_grows_with_text() {
        assert_eq!(lines_for("kısa", 484.0, 13.5), 1);
        assert!(lines_for(&"uzun metin ".repeat(40), 484.0, 13.5) > 3);
        assert_eq!(lines_for("a\nb\nc", 484.0, 13.5), 3);
    }

    #[test]
    fn progress_format() {
        assert_eq!(progress_text(0, 0), "0.0 MB");
        assert_eq!(progress_text(1_048_576, 2_097_152), "1.0 / 2.0 MB (%50)");
    }

    #[test]
    fn status_json_from_core() {
        let v = serde_json::json!({
            "current": "0.8.2", "downloaded": false, "downloading": true, "received": 10, "total": 100, "error": null,
            "info": { "current": "0.8.2", "version": "0.9.0", "title": "t", "notes": "n", "publishedAt": null,
                      "pageUrl": "u", "assetName": "a", "downloadUrl": "d", "size": 100, "sha256": null }
        });
        let s: Status = serde_json::from_value(v).unwrap();
        assert!(s.downloading);
        assert_eq!(s.info.unwrap().version, "0.9.0");
    }
}
