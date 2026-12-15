//! Sunucular sayfası: liste, canlı yoklama durumu, süzme (klasik Servers.tsx ile aynı kurallar)

use crate::i18n::tr;
use slint::ComponentHandle as _;
use crate::{App, SegItem, ServerItem, Services};
use slint::{ModelRc, VecModel};
use std::sync::Mutex;

#[derive(Clone, Default)]
pub struct Row {
    pub name: String,
    pub address: String,
    pub desc: String,
    pub region: String,
    pub tags: String,
    /// 0 yoklanıyor, 1 açık, 2 ulaşılamıyor
    pub state: i32,
    pub online: i64,
    pub max: i64,
    pub ping: u64,
    pub version: String,
    pub motd: String,
}

pub static ROWS: Mutex<Vec<Row>> = Mutex::new(Vec::new());

fn grouped(n: i64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    out.chars().rev().collect()
}

pub fn push(app: &App) {
    let rows = ROWS.lock().unwrap().clone();
    let q = app.get_srv_query().to_lowercase();
    let region = app.get_srv_region().to_string();
    let count = |r: &str| rows.iter().filter(|s| r == "all" || s.region == r).count() as i32;
    let mut shown: Vec<&Row> = rows
        .iter()
        .filter(|s| (region == "all" || s.region == region) && (q.is_empty() || format!("{} {} {}", s.name, s.address, s.tags).to_lowercase().contains(&q)))
        .collect();
    shown.sort_by_key(|s| std::cmp::Reverse(if s.state == 1 { s.online } else { -1 }));
    let items: Vec<ServerItem> = shown
        .iter()
        .map(|s| ServerItem {
            name: s.name.clone().into(),
            address: s.address.clone().into(),
            desc: (if s.state == 1 && !s.motd.trim().is_empty() { s.motd.lines().next().unwrap_or("").to_string() } else { s.desc.clone() }).into(),
            flag: s.region == "tr",
            state: s.state,
            online: if s.max > 0 { format!("{} / {}", grouped(s.online), grouped(s.max)) } else { grouped(s.online) }.into(),
            ping: format!("{} ms", s.ping).into(),
            tone: if s.ping < 80 { 0 } else if s.ping < 180 { 1 } else { 2 },
            version: s.version.clone().into(),
            letter: s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
        })
        .collect();
    app.set_servers(ModelRc::new(VecModel::from(items)));
    app.set_srv_regions(ModelRc::new(VecModel::from(vec![
        SegItem { key: "all".into(), label: tr("Tümü").into(), count: count("all") },
        SegItem { key: "tr".into(), label: tr("Türkiye").into(), count: count("tr") },
        SegItem { key: "global".into(), label: tr("Dünya").into(), count: count("global") },
    ])));
}

/// Geliştirme önizlemesi için örnek sunucular
pub fn demo_rows() -> Vec<Row> {
    let mk = |n: &str, a: &str, d: &str, r: &str, st: i32, on: i64, mx: i64, p: u64, v: &str| Row {
        name: n.into(), address: a.into(), desc: d.into(), region: r.into(), state: st, online: on, max: mx, ping: p, version: v.into(), ..Default::default()
    };
    vec![
        mk("Hypixel", "mc.hypixel.net", "Dünyanın en büyük mini oyun sunucusu.", "global", 1, 41200, 200000, 48, "1.21"),
        mk("TurkMC", "play.turkmc.example", "Türkiye'nin sevilen survival sunucusu.", "tr", 1, 860, 2000, 22, "1.21.4"),
        mk("Skyblock TR", "sky.example.tr", "Ada hayatta kalma, ekonomi ve görevler.", "tr", 1, 310, 1000, 95, "1.20.4"),
        mk("Wynncraft", "play.wynncraft.com", "Devasa MMORPG dünyası.", "global", 1, 2400, 5000, 140, "1.21"),
        mk("Eski Sunucu", "old.example.com", "Artık yanıt vermiyor.", "global", 2, 0, 0, 0, ""),
        mk("Yoklanan", "new.example.com", "Yeni eklendi.", "tr", 0, 0, 0, 0, ""),
    ]
}

pub fn wire(app: &App, svc: Option<Services>) {
    let weak = app.as_weak();
    app.on_srv_changed(move || {
        if let Some(a) = weak.upgrade() {
            push(&a);
        }
    });
    app.on_srv_copy(|addr| {
        let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(addr.to_string()));
    });
    match svc {
        Some(h) => {
            let h2 = h.clone();
            app.on_srv_refresh(move || h2.spawn_servers());
            app.on_srv_join(move |addr| h.join_server(addr.to_string()));
        }
        None => {
            app.on_srv_refresh(|| {});
            app.on_srv_join(|_| {});
        }
    }
}

pub fn demo(app: &App) {
    *ROWS.lock().unwrap() = demo_rows();
    push(app);
}

pub fn shot(_app: &App, _overlay: &str) {}
