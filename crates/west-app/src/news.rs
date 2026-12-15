//! Haberler sayfası: sürüm notları (süzgeçli) ve mod güncellemeleri

use slint::ComponentHandle as _;
use crate::i18n::tr;
use crate::{App, ModItem, NewsItem, SegItem, Services};
use slint::{Color, ModelRc, VecModel};
use std::sync::Mutex;

#[derive(Clone)]
pub struct Note {
    pub title: String,
    pub version: String,
    pub date: String,
    pub release: bool,
    pub summary: String,
}

pub static NOTES: Mutex<Vec<Note>> = Mutex::new(Vec::new());

/// "2026-05-12T10:00:00" → "12 Mayıs 2026"
pub fn date_tr(iso: &str) -> String {
    // tr-keys-begin
    const M: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    // tr-keys-end
    let p: Vec<&str> = iso.get(..10).unwrap_or("").split('-').collect();
    match (p.first().and_then(|v| v.parse::<u32>().ok()), p.get(1).and_then(|v| v.parse::<usize>().ok()), p.get(2).and_then(|v| v.parse::<u32>().ok())) {
        (Some(y), Some(m), Some(d)) if (1..=12).contains(&m) => match west_core::i18n::lang().as_str() {
            "en" => format!("{} {d}, {y}", crate::i18n::tr(M[m - 1])),
            "de" => format!("{d}. {} {y}", crate::i18n::tr(M[m - 1])),
            _ => format!("{d} {} {y}", M[m - 1]),
        },
        _ => iso.to_string(),
    }
}

fn tint(s: &str) -> (Color, Color) {
    let mut h: u32 = 2166136261;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    let hue = (h % 360) as f32;
    (crate::data::hsl(hue, 0.45, 0.2), crate::data::hsl((hue + 40.0) % 360.0, 0.7, 0.62))
}

pub fn push(app: &App) {
    let notes = NOTES.lock().unwrap().clone();
    let filter = app.get_news_filter().to_string();
    let n_rel = notes.iter().filter(|n| n.release).count() as i32;
    let items: Vec<NewsItem> = notes
        .iter()
        .filter(|n| filter == "all" || (filter == "release") == n.release)
        .map(|n| {
            let (a, b) = tint(&n.version);
            NewsItem { title: n.title.clone().into(), version: n.version.clone().into(), date: date_tr(&n.date).into(), kind: "".into(), release: n.release, summary: n.summary.clone().into(), sky_a: a, sky_b: b }
        })
        .collect();
    app.set_news(ModelRc::new(VecModel::from(items)));
    app.set_news_filters(ModelRc::new(VecModel::from(vec![
        SegItem { key: "all".into(), label: tr("Tümü").into(), count: notes.len() as i32 },
        SegItem { key: "release".into(), label: tr("Tam sürümler").into(), count: n_rel },
        SegItem { key: "snapshot".into(), label: tr("Snapshot'lar").into(), count: notes.len() as i32 - n_rel },
    ])));
    crate::home::refresh_news(app);
}

pub fn mod_items(list: Vec<west_core::news::ModUpdate>) -> Vec<ModItem> {
    list.into_iter()
        .map(|m| ModItem {
            letter: m.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
            meta: format!("{} · Minecraft {} · {} · {} indirme", date_tr(&m.date), m.game_versions.join(", "), m.loaders.join(", "), m.downloads).into(),
            version: m.version_number.into(),
            title: m.title.into(),
        })
        .collect()
}

pub fn demo_notes() -> Vec<Note> {
    vec![
        Note { title: "Minecraft 26.2: Yeni Dünya".into(), version: "26.2".into(), date: "2026-11-24".into(), release: true, summary: "Yeni biyomlar, geliştirilmiş mağaralar ve çok sayıda hata düzeltmesi bu büyük güncellemede.".into() },
        Note { title: "Snapshot 26w48a".into(), version: "26w48a".into(), date: "2026-11-27".into(), release: false, summary: "Deneysel özellikler ve performans iyileştirmeleri.".into() },
        Note { title: "Minecraft 1.21.11".into(), version: "1.21.11".into(), date: "2026-10-02".into(), release: true, summary: "Küçük düzeltmeler ve denge değişiklikleri.".into() },
    ]
}

pub fn wire(app: &App, svc: Option<Services>) {
    let weak = app.as_weak();
    app.on_news_changed(move || {
        if let Some(a) = weak.upgrade() {
            push(&a);
        }
    });
    crate::news_assets::wire(app, svc.clone());
    if let Some(h) = svc {
        h.load_remote();
    }
}

pub fn demo(app: &App) {
    *NOTES.lock().unwrap() = demo_notes();
    push(app);
}

/// `WEST_OVERLAY=newsassets`: Yeni bloklar ve sesler sekmesi örnek verisiyle
pub fn shot(app: &App, overlay: &str) {
    if overlay == "newsassets" {
        app.set_news_tab("assets".into());
        crate::news_assets::demo(app);
    }
}
