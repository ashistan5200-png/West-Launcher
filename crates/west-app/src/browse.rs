//! Keşfet sayfası: Modrinth/CurseForge araması (tür, yükleyici, sıralama, sayfalama)

use slint::ComponentHandle as _;
use crate::{App, HitItem, SegItem, Services};
use slint::{ModelRc, VecModel};
use west_core::content::{ContentHit, Kind, SearchQuery};

pub const PAGE: u32 = 20;

fn seg(k: &str, l: &str) -> SegItem {
    SegItem { key: k.into(), label: l.into(), count: -1 }
}

pub fn kinds() -> Vec<SegItem> {
    vec![seg("mod", "Modlar"), seg("modpack", "Modpack'ler"), seg("resourcepack", "Resource Pack'ler"), seg("shader", "Shader'lar")]
}
pub fn loaders() -> Vec<SegItem> {
    vec![seg("", "Hepsi"), seg("fabric", "Fabric"), seg("neoforge", "NeoForge"), seg("forge", "Forge"), seg("quilt", "Quilt")]
}
pub fn sorts() -> Vec<SegItem> {
    vec![seg("relevance", "En alakalı"), seg("downloads", "En çok indirilen"), seg("updated", "Son güncellenen")]
}

pub fn query(app: &App) -> SearchQuery {
    let kind = match app.get_br_kind().as_str() {
        "modpack" => Kind::Modpack,
        "resourcepack" => Kind::Resourcepack,
        "shader" => Kind::Shader,
        _ => Kind::Mod,
    };
    let loader = app.get_br_loader().to_string();
    let ver = app.get_br_version().trim().to_string();
    SearchQuery {
        query: app.get_br_query().trim().to_string(),
        kind: Some(kind),
        game_version: (!ver.is_empty()).then_some(ver),
        loader: (!loader.is_empty() && kind == Kind::Mod).then_some(loader),
        sort: Some(app.get_br_sort().to_string()),
        limit: Some(PAGE),
        offset: Some((app.get_br_page() as u32 - 1) * PAGE),
        sources: Some(vec![west_core::content::Source::Modrinth]),
        categories: None,
        environment: None,
    }
}

fn count(n: u64) -> String {
    if n >= 1_000_000 { format!("{:.1} Mn", n as f64 / 1e6) } else if n >= 1000 { format!("{:.0} B", n as f64 / 1e3) } else { n.to_string() }
}

pub fn item(h: &ContentHit) -> HitItem {
    let mut tags: Vec<String> = h.loaders.iter().filter(|l| ["fabric", "forge", "neoforge", "quilt"].contains(&l.as_str())).take(3).map(|l| {
        let mut c = l.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    }).collect();
    if let (Some(f), Some(l)) = (h.versions.iter().find(|v| v.chars().next().is_some_and(|c| c.is_ascii_digit())), h.versions.last()) {
        tags.push(if f == l { f.clone() } else { format!("{l} – {f}") });
    }
    tags.extend(h.categories.iter().take(2).cloned());
    let hue = (crate::data::hash(&h.id) % 360) as f32;
    HitItem {
        title: h.title.clone().into(),
        author: h.author.clone().into(),
        desc: h.description.clone().into(),
        tags: tags.join("  ·  ").into(),
        downloads: count(h.downloads).into(),
        letter: h.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
        color: crate::data::hsl(hue, 0.55, 0.45),
        url: h.url.clone().into(),
    }
}

pub fn show(app: &App, hits: &[ContentHit], total: u64, error: Option<String>) {
    let items: Vec<HitItem> = hits.iter().map(item).collect();
    app.set_br_hits(ModelRc::new(VecModel::from(items)));
    let pages = ((total as f64) / PAGE as f64).ceil().max(1.0) as i32;
    app.set_br_pages(pages.min(500));
    app.set_br_total(total.min(i32::MAX as u64) as i32);
    app.set_br_loading(false);
    app.set_br_error(error.unwrap_or_default().into());
}

pub fn demo(app: &App) {
    app.set_br_kinds(ModelRc::new(VecModel::from(kinds())));
    app.set_br_loaders(ModelRc::new(VecModel::from(loaders())));
    app.set_br_sorts(ModelRc::new(VecModel::from(sorts())));
    let mk = |t: &str, a: &str, d: &str, dl: u64| ContentHit {
        source: west_core::content::Source::Modrinth, id: t.into(), slug: t.into(), title: t.into(), description: d.into(), author: a.into(), icon: None,
        downloads: dl, kind: Kind::Mod, categories: vec!["optimization".into(), "utility".into()], url: String::new(), also_on: None,
        client_side: None, server_side: None, versions: vec!["1.21".into(), "26.2".into()], loaders: vec!["fabric".into(), "neoforge".into()],
        updated: None, gallery: vec![],
    };
    let hits = vec![
        mk("Sodium", "jellysquid3", "Modern rendering engine and client-side optimization mod for Minecraft.", 98_000_000),
        mk("Lithium", "jellysquid3", "No-compromises game logic and server optimization mod.", 52_000_000),
        mk("Iris Shaders", "coderbot", "A modern shader pack loader that is compatible with Sodium.", 41_000_000),
        mk("Mod Menu", "Prospector", "Adds a mod menu to view the list of mods you have installed.", 70_000_000),
        mk("FerriteCore", "malte0811", "Memory usage optimizations.", 30_000_000),
    ];
    show(app, &hits, 4821, None);
}

pub fn wire(app: &App, svc: Option<Services>) {
    app.set_br_kinds(ModelRc::new(VecModel::from(kinds())));
    app.set_br_loaders(ModelRc::new(VecModel::from(loaders())));
    app.set_br_sorts(ModelRc::new(VecModel::from(sorts())));
    if let Some(h) = svc {
        let (weak, h2) = (app.as_weak(), h.clone());
        app.on_br_search(move || {
            if let Some(a) = weak.upgrade() {
                h2.browse(query(&a));
            }
        });
        h.browse(query(app));
    }
}

pub fn shot(_app: &App, _overlay: &str) {}

/// Kurulum için hedef paketi seçip Keşfet'i o paketin yükleyici/sürümüne göre süzer (Paket H doldurur)
pub fn target_instance(_app: &App, _id: &str) {}

/// Proje ayrıntı penceresini açar (Paket H doldurur)
pub fn open_project(_app: &App, _id: &str) {}
