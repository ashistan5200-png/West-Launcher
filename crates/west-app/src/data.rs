//! Arayüz için veri hazırlama: paket listesi, süzme, sıralama ve biçimlendirme (klasik launcher'daki Library.tsx ile aynı kurallar).

use slint::ComponentHandle as _;
use crate::i18n::{tr, trf};
use crate::{App, ChipItem, InstanceItem, Services};
use chrono::{DateTime, Utc};
use slint::Color;
use slint::{ModelRc, VecModel};
use west_core::instance::{Instance, InstanceManager, LoaderKind};
use west_core::paths::Paths;

#[derive(Clone)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub mc: String,
    pub loader: String,
    pub secs: u64,
    pub last: Option<DateTime<Utc>>,
    pub created: DateTime<Utc>,
    pub group: String,
    pub template: bool,
    pub seed: String,
}

pub fn loader_key(k: LoaderKind) -> &'static str {
    match k {
        LoaderKind::Vanilla => "vanilla",
        LoaderKind::Fabric => "fabric",
        LoaderKind::Quilt => "quilt",
        LoaderKind::Forge => "forge",
        LoaderKind::NeoForge => "neoforge",
    }
}

pub fn loader_label(k: &str) -> &'static str {
    match k {
        "fabric" => "Fabric",
        "quilt" => "Quilt",
        "forge" => "Forge",
        "neoforge" => "NeoForge",
        _ => "Vanilla",
    }
}

pub fn from_instances(list: &[Instance]) -> Vec<Entry> {
    list.iter()
        .map(|i| Entry {
            id: i.id.clone(),
            name: i.name.clone(),
            mc: i.mc_version.clone(),
            loader: loader_key(i.loader.kind).into(),
            secs: i.total_play_secs,
            last: i.last_played,
            created: i.created,
            group: i.group.clone().unwrap_or_default(),
            template: i.is_template,
            seed: i.cover_seed.clone().unwrap_or_else(|| i.id.clone()),
        })
        .collect()
}

/// Geliştirme önizlemesi: gerçek veri yoksa örnek paketler
pub fn demo() -> Vec<Entry> {
    let now = Utc::now();
    let mk = |id: &str, name: &str, mc: &str, l: &str, secs: u64, ago_h: i64| Entry {
        id: id.into(), name: name.into(), mc: mc.into(), loader: l.into(), secs,
        last: Some(now - chrono::Duration::hours(ago_h)), created: now - chrono::Duration::days(40), group: String::new(), template: false, seed: id.into(),
    };
    vec![
        mk("a", "Hayatta Kalma", "1.21.11", "fabric", 98_000, 5),
        mk("b", "Yaratıcı Dünya", "1.21.1", "neoforge", 21_000, 52),
        mk("c", "Mini Oyunlar", "26.2", "fabric", 4_300, 200),
        mk("d", "Eski Dünya", "1.16.5", "forge", 310_000, 900),
        mk("e", "Temiz Vanilla", "1.21.4", "vanilla", 600, 3000),
        mk("f", "Shader Denemesi", "1.20.1", "quilt", 7_200, 24),
    ]
}

pub fn duration(secs: u64) -> String {
    if secs < 60 {
        return trf("{0} sn", &[&secs]);
    }
    let (h, m) = (secs / 3600, (secs % 3600) / 60);
    if h > 0 { trf("{0} sa {1} dk", &[&h, &m]) } else { trf("{0} dk", &[&m]) }
}

pub fn relative(t: Option<DateTime<Utc>>) -> String {
    let Some(t) = t else { return tr("Hiç oynanmadı") };
    let d = (Utc::now() - t).num_seconds().max(0);
    match d {
        0..=59 => tr("Az önce"),
        60..=3599 => trf("{0} dakika önce", &[&(d / 60)]),
        3600..=86399 => trf("{0} saat önce", &[&(d / 3600)]),
        86400..=172799 => tr("Dün"),
        172800..=604799 => trf("{0} gün önce", &[&(d / 86400)]),
        604800..=2591999 => trf("{0} hafta önce", &[&(d / 604800)]),
        2592000..=31535999 => trf("{0} ay önce", &[&(d / 2592000)]),
        _ => trf("{0} yıl önce", &[&(d / 31536000)]),
    }
}

pub fn hash(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(16777619);
    }
    h
}

pub fn hsl(h: f32, s: f32, l: f32) -> Color {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    Color::from_rgb_u8(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
}

pub struct Library {
    pub items: Vec<InstanceItem>,
    pub filters: Vec<ChipItem>,
    pub eyebrow: String,
}

/// `sort`: 0 son oynanan, 1 ad, 2 en çok oynanan, 3 en yeni eklenen, 4 Minecraft sürümü
pub fn library(all: &[Entry], running: &[String], query: &str, filter: &str, sort: i32) -> Library {
    let q = query.to_lowercase();
    let mut list: Vec<&Entry> = all
        .iter()
        .filter(|i| {
            if filter == "templates" { i.template } else if i.template { return false } else { true }
        })
        .filter(|i| filter == "all" || filter == "templates" || i.loader == filter)
        .filter(|i| q.is_empty() || i.name.to_lowercase().contains(&q) || i.mc.contains(&q) || i.group.to_lowercase().contains(&q))
        .collect();
    let vcmp = |a: &str, b: &str| {
        let p = |s: &str| s.split(|c| c == '.' || c == '-').map(|n| n.parse::<u32>().unwrap_or(0)).collect::<Vec<_>>();
        p(b).cmp(&p(a))
    };
    match sort {
        1 => list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        2 => list.sort_by(|a, b| b.secs.cmp(&a.secs)),
        3 => list.sort_by(|a, b| b.created.cmp(&a.created)),
        4 => list.sort_by(|a, b| vcmp(&a.mc, &b.mc)),
        _ => list.sort_by(|a, b| b.last.cmp(&a.last)),
    }
    let items = list
        .iter()
        .map(|i| {
            let h = hash(&i.seed);
            let hue = (h % 360) as f32;
            let run = running.contains(&i.id);
            let meta = format!("{} · {}", i.mc, if run { tr("Oynanıyor") } else if i.secs > 0 { duration(i.secs) } else { relative(i.last) });
            InstanceItem {
                id: i.id.clone().into(),
                name: i.name.clone().into(),
                mc: i.mc.clone().into(),
                loader: loader_label(&i.loader).into(),
                loader_kind: i.loader.clone().into(),
                meta: meta.clone().into(),
                playtime: if i.secs > 0 { duration(i.secs) } else { "—".into() }.into(),
                ago: relative(i.last).into(),
                running: run,
                sky_a: hsl(hue, 0.45, 0.2),
                sky_b: hsl((hue + 40.0) % 360.0, 0.7, 0.62),
                sun: 0.2 + ((h >> 8) % 60) as f32 / 100.0,
                initial: i.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
                group: i.group.clone().into(),
                detail: format!("Minecraft {} · {}", i.mc, loader_label(&i.loader)).into(),
                played: relative(i.last).into(),
            }
        })
        .collect();
    let mut counts = std::collections::HashMap::<String, i32>::new();
    let (mut n_all, mut n_t) = (0, 0);
    for i in all {
        if i.template {
            n_t += 1;
        } else {
            n_all += 1;
            *counts.entry(i.loader.clone()).or_default() += 1;
        }
    }
    let mut filters = vec![ChipItem { key: "all".into(), label: tr("Tümü").into(), count: n_all }];
    for k in ["fabric", "quilt", "forge", "neoforge", "vanilla"] {
        if let Some(c) = counts.get(k) {
            filters.push(ChipItem { key: k.into(), label: loader_label(k).into(), count: *c });
        }
    }
    if n_t > 0 {
        filters.push(ChipItem { key: "templates".into(), label: tr("Şablonlar").into(), count: n_t });
    }
    let total: u64 = all.iter().map(|i| i.secs).sum();
    Library { items, filters, eyebrow: trf("{0} instance · toplam {1}", &[&n_all, &duration(total)]) }
}

thread_local! {
    static ALL: std::cell::RefCell<Vec<Entry>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub fn refresh_library(app: &App) {
    ALL.with(|all| {
        let lib = library(&all.borrow(), &crate::host::running_ids(), app.get_lib_query().as_str(), app.get_lib_filter().as_str(), app.get_lib_sort());
        app.set_lib_items(ModelRc::new(VecModel::from(lib.items)));
        app.set_lib_filters(ModelRc::new(VecModel::from(lib.filters)));
        app.set_lib_eyebrow(lib.eyebrow.into());
        let home = library(&all.borrow(), &crate::host::running_ids(), "", "all", 0);
        app.set_instances(ModelRc::new(VecModel::from(home.items)));
    });
}

/// Diskten paketleri yeniden okur (oluşturma/aktarma/geri yükleme sonrası)
/// Disk okuması arka planda yapılır; yalnızca en yeni isteğin sonucu uygulanır
pub fn reload(app: &App) {
    use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
    static GEN: AtomicU64 = AtomicU64::new(0);
    let my = GEN.fetch_add(1, SeqCst) + 1;
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let paths = crate::host::paths();
        let entries = from_instances(&InstanceManager::new(&paths).list().unwrap_or_default());
        let _ = weak.upgrade_in_event_loop(move |app| {
            if GEN.load(SeqCst) != my {
                return;
            }
            ALL.with(|a| *a.borrow_mut() = entries.clone());
            let home = library(&entries, &crate::host::running_ids(), "", "all", 0);
            app.set_instances(ModelRc::new(VecModel::from(home.items)));
            refresh_library(&app);
            crate::detail::sync_inst(&app);
            crate::detail::sync_running(&app);
            crate::home::refresh_hero(&app);
        });
    });
}

pub fn wire(app: &App, svc: Option<Services>) {
    let paths = Paths::new(Paths::default_root());
    let mut entries = from_instances(&InstanceManager::new(&paths).list().unwrap_or_default());
    if entries.is_empty() && svc.is_none() {
        entries = demo();
    }
    ALL.with(|a| *a.borrow_mut() = entries.clone());
    // Ana sayfa: en son oynanan
    let home = library(&entries, &crate::host::running_ids(), "", "all", 0);
    app.set_instances(ModelRc::new(VecModel::from(home.items)));
    refresh_library(app);
    let weak = app.as_weak();
    app.on_lib_changed(move || {
        if let Some(a) = weak.upgrade() {
            refresh_library(&a);
        }
    });
}

pub fn shot(_app: &App, _overlay: &str) {}
