//! Keşfet sayfası (Paket H): Modrinth/CurseForge araması, filtreler, proje ayrıntı penceresi ve kurulum akışı.
//! Ağ işleri `svc/browse.rs`'de; burada modeller, filtre durumu ve olay bağlantıları var.

use crate::i18n::{tr, trf};
use crate::svc::Pending;
use crate::{App, BrowseState, CatGroup, CatItem, DescPara, HitItem, PickItem, PickRow, PickerState, ProjectState, SegItem, Services, VerRow};
use slint::{ComponentHandle as _, Image, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use west_core::content::modrinth::Tags;
use west_core::content::{ContentHit, Kind, SearchQuery, Source};
use west_core::instance::{Instance, LoaderKind};

pub const PAGE: u32 = 25;
/// Modrinth aramasında ulaşılabilecek en derin kayıt (daha ötesi boş döner)
const MAX_OFFSET: u64 = 10_000;
const LOADER_KEYS: [&str; 4] = ["fabric", "neoforge", "forge", "quilt"];

/// En çok `CAP` simge tutar; dolunca en eskiler atılır (kaydırdıkça bellek şişmesin)
#[derive(Default)]
struct IconCache {
    map: HashMap<String, Image>,
    order: std::collections::VecDeque<String>,
}

impl IconCache {
    const CAP: usize = 300;
    fn get(&self, k: &str) -> Option<&Image> {
        self.map.get(k)
    }
    fn contains_key(&self, k: &str) -> bool {
        self.map.contains_key(k)
    }
    fn insert(&mut self, k: String, v: Image) {
        if self.map.insert(k.clone(), v).is_none() {
            self.order.push_back(k);
            while self.order.len() > Self::CAP {
                if let Some(old) = self.order.pop_front() {
                    self.map.remove(&old);
                }
            }
        }
    }
}

thread_local! {
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
    static HITS: RefCell<Vec<ContentHit>> = const { RefCell::new(Vec::new()) };
    static TAGS: RefCell<Option<Tags>> = const { RefCell::new(None) };
    static CATS: RefCell<BTreeSet<String>> = const { RefCell::new(BTreeSet::new()) };
    static CLOSED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static INSTALLED: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    static TARGET: RefCell<Option<Instance>> = const { RefCell::new(None) };
    static LAST_KIND: RefCell<String> = RefCell::new(String::new());
    static PENDING: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static PROJECT: RefCell<Option<Pending>> = const { RefCell::new(None) };
    static ICONS: RefCell<IconCache> = RefCell::new(IconCache::default());
    static ICON_GEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static PROJ_GEN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn svc() -> Option<Services> {
    SVC.with(|s| s.borrow().clone())
}

fn seg(k: &str, l: &str) -> SegItem {
    SegItem { key: k.into(), label: l.into(), count: -1 }
}

fn st(app: &App) -> BrowseState<'_> {
    app.global::<BrowseState>()
}

// ───────────── saf yardımcılar (birim testli) ─────────────

pub fn count(n: u64) -> String {
    if n >= 1_000_000 {
        trf("{0} Mn", &[&format!("{:.1}", n as f64 / 1e6)])
    } else if n >= 1000 {
        trf("{0} B", &[&format!("{:.0}", n as f64 / 1e3)])
    } else {
        n.to_string()
    }
}

/// "2024-05-01T12:00:00Z" → "2024-05-01"
pub fn date(s: &str) -> String {
    s.chars().take(10).collect()
}

/// "fabric-api" → "Fabric api"; ilk harf büyük, tire boşluk
pub fn pretty(name: &str) -> String {
    let t = name.replace(['-', '_'], " ");
    let mut c = t.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

fn is_release(v: &str) -> bool {
    let p: Vec<&str> = v.split('.').collect();
    (2..=3).contains(&p.len()) && p.iter().all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
}

/// Desteklenen sürümlerin özeti: "1.20 – 1.21.4"
pub fn version_range(v: &[String]) -> Option<String> {
    let rel: Vec<&String> = v.iter().filter(|x| is_release(x)).collect();
    match (rel.first(), rel.last()) {
        (Some(f), Some(l)) if f == l => Some((*f).clone()),
        (Some(f), Some(l)) => Some(format!("{f} – {l}")),
        _ => None,
    }
}

/// İçerik bu instance'a kurulabilir mi? Değilse nedeni (klasik `incompatibility` ile aynı kurallar)
pub fn incompatibility(p: &Pending, inst: &Instance) -> Option<String> {
    if !p.versions.is_empty() && !p.versions.contains(&inst.mc_version) {
        return Some(trf("Minecraft {0} desteklenmiyor", &[&inst.mc_version]));
    }
    if p.kind == Kind::Mod {
        if inst.loader.kind == LoaderKind::Vanilla {
            return Some(tr("Vanilla instance'a mod kurulamaz"));
        }
        let key = crate::data::loader_key(inst.loader.kind);
        let ok = p.loaders.is_empty() || p.loaders.iter().any(|l| l == key) || (inst.loader.kind == LoaderKind::Quilt && p.loaders.iter().any(|l| l == "fabric"));
        if !ok {
            return Some(trf("{0} desteklenmiyor", &[&crate::data::loader_label(key)]));
        }
    }
    None
}

fn side_label(h: &ContentHit) -> String {
    let (c, s) = (h.client_side.as_deref().unwrap_or("unknown"), h.server_side.as_deref().unwrap_or("unknown"));
    if c == "unknown" || s == "unknown" {
        String::new()
    } else if s == "unsupported" {
        tr("İstemci")
    } else if c == "unsupported" {
        tr("Sunucu")
    } else if c == "required" && s == "required" {
        tr("İstemci + sunucu")
    } else if c == "optional" {
        tr("Sunucu (istemcide isteğe bağlı)")
    } else {
        tr("İstemci (sunucuda isteğe bağlı)")
    }
}

/// Markdown'ı Slint paragraflarına çevirir: (tür, metin, bağlantı).
/// Türler: 0 paragraf, 1-3 başlık, 4 liste öğesi, 5 kod, 6 alıntı, 7 kalın paragraf. Görseller ve ham HTML atlanır.
pub fn markdown(src: &str) -> Vec<(i32, String, String)> {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    struct S {
        out: Vec<(i32, String, String)>,
        cur: String,
        kind: i32,
        url: String,
        link: usize,
        strong: usize,
        plain: bool,
        item: usize,
        quote: usize,
        img: usize,
    }
    impl S {
        fn base(&self) -> i32 {
            if self.item > 0 { 4 } else if self.quote > 0 { 6 } else { 0 }
        }
        fn flush(&mut self) {
            let text = self.cur.trim_end().to_string();
            let kind = self.kind;
            if !text.trim().is_empty() && self.out.len() < 300 {
                let url = if self.link * 2 >= text.chars().count() { self.url.clone() } else { String::new() };
                let text = if kind == 4 { format!("•  {}", text.trim_start()) } else if kind == 5 { text } else { text.trim_start().to_string() };
                self.out.push((kind, text.chars().take(3000).collect(), url));
            }
            self.cur.clear();
            self.url.clear();
            self.link = 0;
            self.plain = false;
            self.kind = self.base();
        }
        fn push(&mut self, t: &str, in_link: bool) {
            if self.img > 0 {
                return;
            }
            if self.strong == 0 && !t.trim().is_empty() {
                self.plain = true;
            }
            if in_link {
                self.link += t.chars().count();
            }
            self.cur.push_str(t);
        }
    }
    let mut s = S { out: vec![], cur: String::new(), kind: 0, url: String::new(), link: 0, strong: 0, plain: false, item: 0, quote: 0, img: 0 };
    let mut in_link = 0usize;
    let mut saw_strong = false;
    for ev in Parser::new_ext(src, Options::ENABLE_STRIKETHROUGH) {
        match ev {
            Event::Start(Tag::Heading { level, .. }) => {
                s.flush();
                s.kind = (level as usize).min(3) as i32;
            }
            Event::Start(Tag::Paragraph) => {
                s.flush();
                saw_strong = false;
            }
            Event::Start(Tag::Item) => {
                s.flush();
                s.item += 1;
                s.kind = 4;
            }
            Event::Start(Tag::BlockQuote(_)) => {
                s.flush();
                s.quote += 1;
                s.kind = 6;
            }
            Event::Start(Tag::CodeBlock(_)) => {
                s.flush();
                s.kind = 5;
            }
            Event::Start(Tag::Strong) => {
                s.strong += 1;
                saw_strong = true;
            }
            Event::Start(Tag::Link { dest_url, .. }) => {
                in_link += 1;
                if s.url.is_empty() {
                    s.url = dest_url.to_string();
                }
            }
            Event::Start(Tag::Image { .. }) => s.img += 1,
            Event::End(TagEnd::Image) => s.img = s.img.saturating_sub(1),
            Event::End(TagEnd::Strong) => s.strong = s.strong.saturating_sub(1),
            Event::End(TagEnd::Link) => in_link = in_link.saturating_sub(1),
            Event::End(TagEnd::Paragraph) => {
                if saw_strong && !s.plain && s.kind == 0 {
                    s.kind = 7;
                }
                s.flush();
            }
            Event::End(TagEnd::Heading(_)) | Event::End(TagEnd::CodeBlock) => s.flush(),
            Event::End(TagEnd::Item) => {
                s.flush();
                s.item = s.item.saturating_sub(1);
                s.kind = s.base();
            }
            Event::End(TagEnd::BlockQuote(_)) => {
                s.flush();
                s.quote = s.quote.saturating_sub(1);
                s.kind = s.base();
            }
            Event::Text(t) => s.push(&t, in_link > 0),
            Event::Code(t) => s.push(&t, in_link > 0),
            Event::SoftBreak => s.push(" ", in_link > 0),
            Event::HardBreak => s.push("\n", in_link > 0),
            Event::Rule => s.flush(),
            _ => {}
        }
    }
    s.flush();
    s.out
}

// ───────────── sorgu ─────────────

pub fn kinds(target: Option<&Instance>) -> Vec<SegItem> {
    let vanilla = target.is_some_and(|i| i.loader.kind == LoaderKind::Vanilla);
    let mut v = Vec::new();
    if !vanilla {
        v.push(seg("mod", &tr("Modlar")));
    }
    if target.is_none() {
        v.push(seg("modpack", &tr("Modpack'ler")));
    }
    v.push(seg("resourcepack", &tr("Resource Pack'ler")));
    v.push(seg("shader", &tr("Shader'lar")));
    if target.is_none() {
        v.push(seg("cf", &tr("CurseForge Modları")));
    }
    v
}
pub fn loaders() -> Vec<SegItem> {
    let mut v = vec![seg("", &tr("Hepsi"))];
    v.extend(LOADER_KEYS.iter().map(|k| seg(k, crate::data::loader_label(k))));
    v
}
pub fn sorts() -> Vec<SegItem> {
    vec![
        seg("relevance", &tr("En alakalı")),
        seg("downloads", &tr("En çok indirilen")),
        seg("follows", &tr("En çok takip edilen")),
        seg("newest", &tr("En yeni")),
        seg("updated", &tr("Son güncellenen")),
    ]
}

fn kind_of(k: &str) -> Kind {
    match k {
        "modpack" => Kind::Modpack,
        "resourcepack" => Kind::Resourcepack,
        "shader" => Kind::Shader,
        _ => Kind::Mod,
    }
}

pub fn query(app: &App) -> SearchQuery {
    let ks = app.get_br_kind().to_string();
    let cf = ks == "cf";
    let kind = kind_of(&ks);
    let loader = app.get_br_loader().to_string();
    let ver = app.get_br_version().trim().to_string();
    let env = st(app).get_env().to_string();
    let cats: Vec<String> = CATS.with(|c| c.borrow().iter().cloned().collect());
    SearchQuery {
        query: app.get_br_query().trim().to_string(),
        kind: Some(kind),
        game_version: (!ver.is_empty()).then_some(ver),
        loader: (!loader.is_empty() && matches!(kind, Kind::Mod | Kind::Modpack)).then_some(loader),
        sort: Some(app.get_br_sort().to_string()),
        limit: Some(PAGE),
        offset: Some((app.get_br_page().max(1) as u32 - 1) * PAGE),
        sources: Some(vec![if cf { Source::Curseforge } else { Source::Modrinth }]),
        categories: (!cf && !cats.is_empty()).then_some(cats),
        environment: (!cf && kind == Kind::Mod && env != "all").then_some(env),
    }
}

fn active_filters(app: &App) -> i32 {
    let target = TARGET.with(|t| t.borrow().is_some());
    let mut n = CATS.with(|c| c.borrow().len()) as i32;
    if !target {
        n += (!app.get_br_version().is_empty()) as i32 + (!app.get_br_loader().is_empty()) as i32;
    }
    n + (st(app).get_env() != "all") as i32
}

// ───────────── sonuç kartları ─────────────

pub fn item(h: &ContentHit, installed: bool) -> HitItem {
    let mut tags: Vec<String> = h
        .loaders
        .iter()
        .filter(|l| LOADER_KEYS.contains(&l.as_str()))
        .take(4)
        .map(|l| crate::data::loader_label(l).to_string())
        .collect();
    if let Some(r) = version_range(&h.versions) {
        tags.push(r);
    }
    tags.extend(h.categories.iter().take(3).map(|c| tr(&pretty(c))));
    let hue = (crate::data::hash(&h.id) % 360) as f32;
    let icon = h.icon.as_ref().and_then(|u| ICONS.with(|i| i.borrow().get(u).cloned()));
    HitItem {
        title: h.title.clone().into(),
        author: h.author.clone().into(),
        desc: h.description.clone().into(),
        tags: tags.join("  ·  ").into(),
        downloads: count(h.downloads).into(),
        letter: h.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
        color: crate::data::hsl(hue, 0.55, 0.45),
        url: h.url.clone().into(),
        id: h.id.clone().into(),
        source: if h.source == Source::Curseforge { "curseforge" } else { "modrinth" }.into(),
        has_icon: icon.is_some(),
        icon: icon.unwrap_or_default(),
        installed,
        side: side_label(h).into(),
        updated: h.updated.as_deref().map(date).unwrap_or_default().into(),
    }
}

fn is_installed(h: &ContentHit) -> bool {
    h.source == Source::Modrinth && INSTALLED.with(|i| i.borrow().contains(&h.id))
}

fn render_hits(app: &App) {
    let items: Vec<HitItem> = HITS.with(|h| h.borrow().iter().map(|x| item(x, is_installed(x))).collect());
    app.set_br_hits(ModelRc::new(VecModel::from(items)));
}

/// Simgeler iner inmez bağlı satırlara yazılır (model baştan kurulmaz, kaydırma yeri korunur)
fn apply_icons(app: &App) {
    let m = app.get_br_hits();
    HITS.with(|h| {
        for (i, hit) in h.borrow().iter().enumerate() {
            if let (Some(u), Some(mut row)) = (hit.icon.as_ref(), m.row_data(i)) {
                if let Some(img) = ICONS.with(|c| c.borrow().get(u).cloned()) {
                    if !row.has_icon {
                        row.has_icon = true;
                        row.icon = img;
                        m.set_row_data(i, row);
                    }
                }
            }
        }
    });
}

fn fetch_icons(hits: &[ContentHit]) {
    let Some(sv) = svc() else { return };
    let urls: Vec<String> = hits.iter().filter_map(|h| h.icon.clone()).filter(|u| !ICONS.with(|i| i.borrow().contains_key(u))).collect();
    if urls.is_empty() {
        return;
    }
    let gen = ICON_GEN.with(|g| {
        g.set(g.get() + 1);
        g.get()
    });
    let list = urls.clone();
    sv.images(
        urls,
        128,
        std::sync::Arc::new(move |a, i, img| {
            if ICON_GEN.with(|g| g.get()) != gen {
                // yeni arama başladı; resim yine de önbelleğe girsin
            }
            ICONS.with(|c| c.borrow_mut().insert(list[i].clone(), img));
            apply_icons(a);
        }),
    );
}

pub fn show(app: &App, hits: &[ContentHit], total: u64, error: Option<String>) {
    HITS.with(|h| *h.borrow_mut() = hits.to_vec());
    render_hits(app);
    fetch_icons(hits);
    let pages = ((total.min(MAX_OFFSET) as f64) / PAGE as f64).ceil().max(1.0) as i32;
    app.set_br_pages(pages);
    app.set_br_total(total.min(i32::MAX as u64) as i32);
    app.set_br_loading(false);
    app.set_br_error(error.unwrap_or_default().into());
}

// ───────────── filtre paneli ─────────────

fn group_title(h: &str) -> String {
    match h {
        "categories" => tr("Kategori"),
        "features" => tr("Özellikler"),
        "resolutions" => tr("Çözünürlük"),
        "performance impact" => tr("Performans etkisi"),
        other => tr(&pretty(other)),
    }
    .to_uppercase()
}

fn render_groups(app: &App) {
    let kind = app.get_br_kind().to_string();
    let groups: Vec<CatGroup> = TAGS.with(|t| {
        let t = t.borrow();
        let Some(t) = t.as_ref() else { return vec![] };
        let mut order: Vec<String> = vec![];
        let mut map: HashMap<String, Vec<String>> = HashMap::new();
        for c in t.categories.iter().filter(|c| c.project_type == kind && !LOADER_KEYS.contains(&c.name.as_str()) && c.name != "vanilla") {
            if !map.contains_key(&c.header) {
                order.push(c.header.clone());
            }
            map.entry(c.header.clone()).or_default().push(c.name.clone());
        }
        let sel = CATS.with(|c| c.borrow().clone());
        order
            .into_iter()
            .map(|h| CatGroup {
                title: group_title(&h).into(),
                open: !CLOSED.with(|c| c.borrow().contains(&h)),
                items: ModelRc::new(VecModel::from(
                    map[&h].iter().map(|n| CatItem { key: n.as_str().into(), label: tr(&pretty(n)).into(), on: sel.contains(n) }).collect::<Vec<_>>(),
                )),
                key: h.into(),
            })
            .collect()
    });
    let s = st(app);
    s.set_groups(ModelRc::new(VecModel::from(groups)));
    s.set_active_filters(active_filters(app));
}

fn render_versions(app: &App) {
    let snap = st(app).get_snapshots();
    let list: Vec<SharedString> = TAGS.with(|t| {
        t.borrow().as_ref().map(|t| t.game_versions.iter().filter(|v| snap || v.version_type == "release").map(|v| SharedString::from(v.version.as_str())).collect()).unwrap_or_default()
    });
    st(app).set_versions(ModelRc::new(VecModel::from(list)));
}

pub fn tags_loaded(app: &App, r: Result<Tags, String>) {
    st(app).set_tags_loading(false);
    if let Ok(t) = r {
        TAGS.with(|x| *x.borrow_mut() = Some(t));
        render_groups(app);
        render_versions(app);
    }
}

fn push_models(app: &App) {
    let target = TARGET.with(|t| t.borrow().clone());
    let mut ks = kinds(target.as_ref());
    if !ks.is_empty() && !ks.iter().any(|k| k.key == app.get_br_kind()) {
        app.set_br_kind(ks[0].key.clone());
    }
    ks.shrink_to_fit();
    app.set_br_kinds(ModelRc::new(VecModel::from(ks)));
    app.set_br_loaders(ModelRc::new(VecModel::from(loaders())));
    app.set_br_sorts(ModelRc::new(VecModel::from(sorts())));
}

/// Dil değişince Rust'ta üretilen metinleri yeniden basar
pub fn retranslate(app: &App) {
    push_models(app);
    if TAGS.with(|t| t.borrow().is_some()) {
        render_groups(app);
    }
    render_hits(app);
}

pub fn demo(app: &App) {
    push_models(app);
    let mk = |t: &str, a: &str, d: &str, dl: u64, side: (&str, &str)| ContentHit {
        source: Source::Modrinth, id: t.into(), slug: t.into(), title: t.into(), description: d.into(), author: a.into(), icon: None,
        downloads: dl, kind: Kind::Mod, categories: vec!["optimization".into(), "utility".into()], url: String::new(), also_on: None,
        client_side: Some(side.0.into()), server_side: Some(side.1.into()), versions: vec!["1.20.1".into(), "1.21".into(), "1.21.4".into()],
        loaders: vec!["fabric".into(), "neoforge".into()], updated: Some("2026-11-28T10:00:00Z".into()), gallery: vec![],
    };
    let hits = vec![
        mk("Sodium", "jellysquid3", "Modern rendering engine and client-side optimization mod for Minecraft.", 98_000_000, ("required", "unsupported")),
        mk("Lithium", "jellysquid3", "No-compromises game logic and server optimization mod.", 52_000_000, ("optional", "optional")),
        mk("Iris Shaders", "coderbot", "A modern shader pack loader that is compatible with Sodium.", 41_000_000, ("required", "unsupported")),
        mk("Mod Menu", "Prospector", "Adds a mod menu to view the list of mods you have installed.", 70_000_000, ("required", "required")),
        mk("FerriteCore", "malte0811", "Memory usage optimizations.", 30_000_000, ("optional", "optional")),
    ];
    INSTALLED.with(|i| {
        i.borrow_mut().insert("Sodium".into());
    });
    let cat = |k: &str| CatItem { key: k.into(), label: tr(&pretty(k)).into(), on: k == "optimization" };
    let s = st(app);
    s.set_groups(ModelRc::new(VecModel::from(vec![
        CatGroup { key: "categories".into(), title: group_title("categories").into(), open: true, items: ModelRc::new(VecModel::from(vec![cat("adventure"), cat("decoration"), cat("optimization"), cat("utility"), cat("technology")])) },
        CatGroup { key: "features".into(), title: group_title("features").into(), open: false, items: ModelRc::new(VecModel::from(vec![cat("fantasy")])) },
    ])));
    s.set_versions(ModelRc::new(VecModel::from(["1.21.4", "1.21.3", "1.21.1", "1.20.6", "1.20.4"].map(SharedString::from).to_vec())));
    s.set_active_filters(1);
    show(app, &hits, 4821, None);
}

// ───────────── hedef instance ─────────────

fn set_target_ui(app: &App, inst: Option<&Instance>) {
    let s = st(app);
    match inst {
        Some(i) => {
            s.set_target_id(i.id.as_str().into());
            s.set_target_name(i.name.as_str().into());
            s.set_target_sub(format!("{} {}", crate::data::loader_label(crate::data::loader_key(i.loader.kind)), i.mc_version).into());
            s.set_target_letter(i.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into());
            s.set_target_color(crate::data::hsl((crate::data::hash(&i.id) % 360) as f32, 0.55, 0.45));
        }
        None => {
            s.set_target_id("".into());
            s.set_target_name("".into());
            s.set_target_sub("".into());
        }
    }
}

/// Kurulum için hedef paketi seçip Keşfet'i o paketin yükleyici/sürümüne göre süzer ve 2. sayfaya geçer
pub fn target_instance(app: &App, id: &str) {
    let Some(sv) = svc() else { return };
    let Ok(inst) = west_core::commands::instance::get_instance(sv.state, id.to_string()) else { return };
    INSTALLED.with(|i| *i.borrow_mut() = sv.installed_ids(id));
    let vanilla = inst.loader.kind == LoaderKind::Vanilla;
    app.set_br_version(inst.mc_version.as_str().into());
    app.set_br_loader(if vanilla { "".into() } else { crate::data::loader_key(inst.loader.kind).into() });
    set_target_ui(app, Some(&inst));
    TARGET.with(|t| *t.borrow_mut() = Some(inst));
    CATS.with(|c| c.borrow_mut().clear());
    let k = app.get_br_kind();
    if vanilla || k == "modpack" || k == "cf" || k.is_empty() {
        app.set_br_kind(if vanilla { "resourcepack" } else { "mod" }.into());
    }
    app.set_br_page(1);
    push_models(app);
    LAST_KIND.with(|l| *l.borrow_mut() = app.get_br_kind().to_string());
    render_groups(app);
    app.set_page(2);
    app.invoke_br_search();
}

fn leave_target(app: &App) {
    TARGET.with(|t| *t.borrow_mut() = None);
    INSTALLED.with(|i| i.borrow_mut().clear());
    set_target_ui(app, None);
    app.set_br_version("".into());
    app.set_br_loader("".into());
    app.set_br_page(1);
    push_models(app);
    render_groups(app);
    app.invoke_br_search();
}

// ───────────── kurulum akışı ─────────────

fn pending_of(h: &ContentHit) -> Pending {
    Pending { id: h.id.clone(), title: h.title.clone(), kind: h.kind, source: h.source, versions: h.versions.clone(), loaders: h.loaders.clone() }
}

fn start_install(app: &App, p: Pending) {
    let Some(sv) = svc() else { return };
    if p.kind == Kind::Modpack {
        run_install(app, &sv, None, p, false);
        return;
    }
    if let Some(t) = TARGET.with(|t| t.borrow().clone()) {
        if let Some(why) = incompatibility(&p, &t) {
            crate::ui_util::toast(app, "error", &why);
            return;
        }
        precheck_then_install(app, &sv, t.id.clone(), p);
        return;
    }
    // hedef seçici
    let list = west_core::commands::instance::list_instances(sv.state).unwrap_or_default();
    let mut rows: Vec<(bool, PickRow)> = list
        .iter()
        .filter(|i| !i.is_template)
        .map(|i| {
            let why = incompatibility(&p, i);
            let key = crate::data::loader_key(i.loader.kind);
            (why.is_none(), PickRow {
                id: i.id.as_str().into(),
                name: i.name.as_str().into(),
                sub: format!("{} {}", crate::data::loader_label(key), i.mc_version).into(),
                color: crate::data::hsl((crate::data::hash(&i.id) % 360) as f32, 0.55, 0.45),
                letter: i.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
                ok: why.is_none(),
                reason: why.unwrap_or_default().into(),
            })
        })
        .collect();
    rows.sort_by_key(|(ok, _)| !*ok);
    let s = app.global::<PickerState>();
    s.set_title(trf("{0} için instance seç", &[&p.title]).into());
    s.set_sub(tr("Uyumlu instance'lar önce gelir").into());
    s.set_msg("".into());
    s.set_busy(false);
    s.set_items(ModelRc::new(VecModel::from(rows.into_iter().map(|r| r.1).collect::<Vec<_>>())));
    s.set_open(true);
    PENDING.with(|x| *x.borrow_mut() = Some(p));
}

fn precheck_then_install(app: &App, sv: &Services, inst_id: String, p: Pending) {
    st(app).set_installing(p.id.as_str().into());
    if p.source != Source::Modrinth {
        run_install(app, sv, Some(inst_id), p, false);
        return;
    }
    let sv2 = sv.clone();
    let (iid, p2) = (inst_id.clone(), p.clone());
    sv.precheck(inst_id, p, move |a, pc| match pc {
        Some(pc) if !pc.problems.is_empty() => {
            let mut lines: Vec<String> = pc.problems.iter().map(|x| format!("• {x}")).collect();
            lines.extend(pc.notes.iter().map(|n| format!("· {n}")));
            let body = format!("{}\n{}", trf("{0} kurulmadan önce dikkat:", &[&p2.title]), lines.join("\n"));
            let (sv3, iid2, p3) = (sv2.clone(), iid.clone(), p2.clone());
            crate::ui_util::confirm(a, &tr("Uyumluluk uyarısı"), &body, &tr("Yine de kur"), true, move |yes| {
                // onay penceresi ayrı bir olaydan döner; arayüz tutamacı Services'ten alınır
                if yes {
                    if let Some(app) = sv3.ui.upgrade() {
                        run_install(&app, &sv3, Some(iid2), p3, false);
                    }
                } else if let Some(app) = sv3.ui.upgrade() {
                    st(&app).set_installing("".into());
                }
            });
        }
        _ => run_install(a, &sv2, Some(iid), p2, false),
    });
}

fn run_install(app: &App, sv: &Services, inst_id: Option<String>, p: Pending, create: bool) {
    st(app).set_installing(p.id.as_str().into());
    if PROJECT.with(|x| x.borrow().as_ref().is_some_and(|x| x.id == p.id)) {
        app.global::<ProjectState>().set_installing(true);
    }
    let p2 = p.clone();
    let target = inst_id.clone();
    sv.install(inst_id, p, create, move |a, r| installed(a, &p2, target, r));
}

fn installed(app: &App, p: &Pending, target: Option<String>, r: crate::svc::InstallOutcome) {
    st(app).set_installing("".into());
    let ps = app.global::<ProjectState>();
    ps.set_installing(false);
    match r {
        Ok((created, rep)) => {
            let extra = rep.installed.len().saturating_sub(1);
            let msg = if p.kind == Kind::Modpack {
                trf("{0} kuruldu", &[&created.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| p.title.clone())])
            } else if let Some(c) = &created {
                trf("{0} için yeni instance oluşturuldu: {1}", &[&p.title, &c.name])
            } else if extra > 0 {
                trf("{0} kuruldu (+{1} bağımlılık)", &[&p.title, &extra])
            } else if rep.installed.is_empty() && !rep.skipped.is_empty() {
                trf("{0} zaten kurulu", &[&p.title])
            } else {
                trf("{0} kuruldu", &[&p.title])
            };
            crate::ui_util::toast(app, "ok", &msg);
            if let Some(w) = rep.warnings.first() {
                crate::ui_util::toast(app, "info", w);
            }
            let tid = TARGET.with(|t| t.borrow().as_ref().map(|i| i.id.clone()));
            if tid.is_some() && tid == target {
                INSTALLED.with(|i| {
                    i.borrow_mut().insert(p.id.clone());
                });
                render_hits(app);
                if ps.get_id() == p.id.as_str() {
                    ps.set_installed(true);
                }
            }
            crate::reload(app);
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

fn picker_wire(app: &App) {
    let s = app.global::<PickerState>();
    let weak = app.as_weak();
    s.on_pick(move |id| {
        let (Some(a), Some(sv)) = (weak.upgrade(), svc()) else { return };
        a.global::<PickerState>().set_open(false);
        if let Some(p) = PENDING.with(|x| x.borrow_mut().take()) {
            precheck_then_install(&a, &sv, id.to_string(), p);
        }
    });
    let weak = app.as_weak();
    s.on_create_new(move || {
        let (Some(a), Some(sv)) = (weak.upgrade(), svc()) else { return };
        a.global::<PickerState>().set_open(false);
        if let Some(p) = PENDING.with(|x| x.borrow_mut().take()) {
            run_install(&a, &sv, None, p, true);
        }
    });
    s.on_cancelled(|| {
        PENDING.with(|x| *x.borrow_mut() = None);
    });
}

// ───────────── proje ayrıntı penceresi ─────────────

fn js(v: &serde_json::Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

fn strs(v: &serde_json::Value) -> Vec<String> {
    v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default()
}

fn reset_project(app: &App) {
    let s = app.global::<ProjectState>();
    s.set_title("".into());
    s.set_author("".into());
    s.set_summary("".into());
    s.set_url("".into());
    s.set_stats("".into());
    s.set_meta("".into());
    s.set_error("".into());
    s.set_tab("about".into());
    s.set_has_icon(false);
    s.set_installed(false);
    s.set_installing(false);
    s.set_paras(ModelRc::new(VecModel::<DescPara>::default()));
    s.set_links(ModelRc::new(VecModel::<PickItem>::default()));
    s.set_versions(ModelRc::new(VecModel::<VerRow>::default()));
    s.set_gallery(ModelRc::new(VecModel::<Image>::default()));
    s.set_gallery_urls(ModelRc::new(VecModel::<SharedString>::default()));
    let t = TARGET.with(|t| t.borrow().clone());
    s.set_target(t.map(|i| trf("{0} ile uyumlu", &[&i.name])).unwrap_or_default().into());
}

/// Proje ayrıntı penceresini açar (Ana sayfa ve Keşfet kullanır); `id` Modrinth proje kimliği ya da slug'dır
pub fn open_project(app: &App, id: &str) {
    open_project_with(app, id, None);
}

fn open_project_with(app: &App, id: &str, hit: Option<&ContentHit>) {
    reset_project(app);
    let s = app.global::<ProjectState>();
    s.set_id(id.into());
    s.set_loading(true);
    s.set_open(true);
    if let Some(h) = hit {
        s.set_title(h.title.as_str().into());
        s.set_author(h.author.as_str().into());
        s.set_summary(h.description.as_str().into());
        s.set_url(h.url.as_str().into());
        s.set_letter(h.title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into());
        s.set_color(crate::data::hsl((crate::data::hash(&h.id) % 360) as f32, 0.55, 0.45));
        if let Some(img) = h.icon.as_ref().and_then(|u| ICONS.with(|i| i.borrow().get(u).cloned())) {
            s.set_icon(img);
            s.set_has_icon(true);
        }
        s.set_installed(is_installed(h));
    }
    PROJ_GEN.with(|g| g.set(g.get() + 1));
    match svc() {
        Some(sv) => sv.project(id.to_string()),
        None => s.set_loading(false),
    }
}

pub fn project_loaded(app: &App, r: Result<(String, serde_json::Value, serde_json::Value), (String, String)>) {
    let s = app.global::<ProjectState>();
    match r {
        Err((id, e)) => {
            if s.get_id() == id.as_str() {
                s.set_loading(false);
                s.set_error(e.into());
            }
        }
        Ok((id, p, vers)) => {
            // kullanıcı bu arada başka projeyi açtıysa eski yanıt yok sayılır
            if !s.get_open() || (s.get_id() != id.as_str() && s.get_id() != js(&p["id"]).as_str() && s.get_id() != js(&p["slug"]).as_str()) {
                return;
            }
            fill_project(app, &p, &vers);
        }
    }
}

fn link(label: &str, url: &str) -> Option<PickItem> {
    (!url.is_empty()).then(|| PickItem { key: url.into(), label: tr(label).into(), sub: "".into() })
}

fn fill_project(app: &App, p: &serde_json::Value, vers: &serde_json::Value) {
    let s = app.global::<ProjectState>();
    let pid = js(&p["id"]);
    let ptype = js(&p["project_type"]);
    let title = js(&p["title"]);
    let game_versions = strs(&p["game_versions"]);
    let loaders: Vec<String> = strs(&p["loaders"]);
    s.set_id(pid.as_str().into());
    s.set_loading(false);
    s.set_title(title.as_str().into());
    s.set_author(trf("{0} tarafından", &[&js(&p["ownerName"])]).into());
    s.set_summary(js(&p["description"]).into());
    s.set_url(format!("https://modrinth.com/{}/{}", if ptype.is_empty() { "mod" } else { &ptype }, js(&p["slug"])).into());
    s.set_letter(title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into());
    s.set_color(crate::data::hsl((crate::data::hash(&pid) % 360) as f32, 0.55, 0.45));
    s.set_stats(
        format!(
            "{}  ·  {}  ·  {}",
            trf("{0} indirme", &[&count(p["downloads"].as_u64().unwrap_or(0))]),
            trf("{0} takipçi", &[&count(p["followers"].as_u64().unwrap_or(0))]),
            trf("Güncellendi: {0}", &[&date(&js(&p["updated"]))])
        )
        .into(),
    );
    let ll: Vec<String> = loaders.iter().filter(|l| LOADER_KEYS.contains(&l.as_str())).map(|l| crate::data::loader_label(l).to_string()).collect();
    let mut meta = ll;
    if let Some(r) = version_range(&game_versions) {
        meta.push(r);
    }
    s.set_meta(meta.join("  ·  ").into());
    let kind = match ptype.as_str() {
        "modpack" => Kind::Modpack,
        "resourcepack" => Kind::Resourcepack,
        "shader" => Kind::Shader,
        _ => Kind::Mod,
    };
    let pending = Pending { id: pid.clone(), title: title.clone(), kind, source: Source::Modrinth, versions: game_versions, loaders };
    s.set_installed(INSTALLED.with(|i| i.borrow().contains(&pid)));
    PROJECT.with(|x| *x.borrow_mut() = Some(pending));
    // bağlantılar
    let links: Vec<PickItem> = [
        link("Kaynak kodu", &js(&p["source_url"])),
        link("Sorun bildir", &js(&p["issues_url"])),
        link("Wiki", &js(&p["wiki_url"])),
        link("Discord", &js(&p["discord_url"])),
    ]
    .into_iter()
    .flatten()
    .collect();
    s.set_links(ModelRc::new(VecModel::from(links)));
    // açıklama
    let paras: Vec<DescPara> = markdown(&js(&p["body"])).into_iter().map(|(k, t, u)| DescPara { kind: k, text: t.into(), url: u.into() }).collect();
    s.set_paras(ModelRc::new(VecModel::from(paras)));
    // sürümler: hedef instance ya da etkin yükleyici/sürüm süzgeci varsa yalnızca uyumlular
    let (want_loader, want_mc) = match TARGET.with(|t| t.borrow().clone()) {
        Some(t) => (if t.loader.kind == LoaderKind::Vanilla { String::new() } else { crate::data::loader_key(t.loader.kind).to_string() }, t.mc_version),
        None => (app.get_br_loader().to_string(), app.get_br_version().to_string()),
    };
    let filtered = !want_loader.is_empty() || !want_mc.is_empty();
    let rows: Vec<VerRow> = vers
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| {
                    let (vl, vg) = (strs(&v["loaders"]), strs(&v["game_versions"]));
                    let ok = (want_loader.is_empty() || vl.iter().any(|l| *l == want_loader) || (want_loader == "quilt" && vl.iter().any(|l| l == "fabric")))
                        && (want_mc.is_empty() || vg.contains(&want_mc));
                    if filtered && !ok {
                        return None;
                    }
                    let name = js(&v["name"]);
                    let num = js(&v["version_number"]);
                    let title = if name.is_empty() { num.clone() } else if name.contains(&num) || num.is_empty() { name } else { format!("{name}  ({num})") };
                    let loaders_s = vl.iter().filter(|l| LOADER_KEYS.contains(&l.as_str())).map(|l| crate::data::loader_label(l)).collect::<Vec<_>>().join(", ");
                    let sub = [loaders_s, version_range(&vg).unwrap_or_else(|| vg.first().cloned().unwrap_or_default()), date(&js(&v["date_published"])), trf("{0} indirme", &[&count(v["downloads"].as_u64().unwrap_or(0))])]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join("  ·  ");
                    let tag = match js(&v["version_type"]).as_str() {
                        "beta" => "Beta",
                        "alpha" => "Alpha",
                        _ => "",
                    };
                    let tag = if filtered { tr("Uyumlu") } else if tag.is_empty() { tr("Kararlı") } else { tag.to_string() };
                    Some(VerRow { id: js(&v["id"]).into(), title: title.into(), sub: sub.into(), tag: tag.into(), ok: filtered })
                })
                .take(60)
                .collect()
        })
        .unwrap_or_default();
    s.set_versions(ModelRc::new(VecModel::from(rows)));
    // simge ve galeri
    let Some(sv) = svc() else { return };
    let gen = PROJ_GEN.with(|g| g.get());
    if let Some(u) = p["icon_url"].as_str().filter(|u| !u.is_empty()) {
        sv.images(vec![u.to_string()], 192, std::sync::Arc::new(move |a, _, img| {
            if PROJ_GEN.with(|g| g.get()) == gen {
                let s = a.global::<ProjectState>();
                s.set_icon(img);
                s.set_has_icon(true);
            }
        }));
    }
    let mut g: Vec<(String, String)> = p["gallery"].as_array().map(|a| a.iter().map(|x| (js(&x["url"]), js(&x["raw_url"]))).filter(|x| !x.0.is_empty()).take(12).collect()).unwrap_or_default();
    g.truncate(12);
    s.set_gallery(ModelRc::new(VecModel::from(vec![Image::default(); g.len()])));
    s.set_gallery_urls(ModelRc::new(VecModel::from(g.iter().map(|x| SharedString::from(if x.1.is_empty() { x.0.as_str() } else { x.1.as_str() })).collect::<Vec<_>>())));
    sv.images(g.into_iter().map(|x| x.0).collect(), 640, std::sync::Arc::new(move |a, i, img| {
        if PROJ_GEN.with(|g| g.get()) == gen {
            let m = a.global::<ProjectState>().get_gallery();
            if i < m.row_count() {
                m.set_row_data(i, img);
            }
        }
    }));
}

fn project_wire(app: &App) {
    let s = app.global::<ProjectState>();
    let weak = app.as_weak();
    s.on_close(move || {
        if let Some(a) = weak.upgrade() {
            a.global::<ProjectState>().set_open(false);
            PROJ_GEN.with(|g| g.set(g.get() + 1));
        }
    });
    let weak = app.as_weak();
    s.on_install(move || {
        if let (Some(a), Some(p)) = (weak.upgrade(), PROJECT.with(|x| x.borrow().clone())) {
            start_install(&a, p);
        }
    });
    s.on_open_url(|u| crate::platform::open_url(&u));
}

// ───────────── bağlantılar ─────────────

fn refresh_search(app: &App) {
    let kind = app.get_br_kind().to_string();
    let changed = LAST_KIND.with(|l| l.replace(kind.clone()) != kind);
    if changed {
        CATS.with(|c| c.borrow_mut().clear());
        render_groups(app);
    }
    st(app).set_active_filters(active_filters(app));
}

pub fn wire(app: &App, svc_opt: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc_opt.clone());
    push_models(app);
    picker_wire(app);
    project_wire(app);
    let s = st(app);
    let weak = app.as_weak();
    s.on_open_hit(move |i| {
        let Some(a) = weak.upgrade() else { return };
        let hit = HITS.with(|h| h.borrow().get(i as usize).cloned());
        if let Some(h) = hit {
            if h.source == Source::Curseforge {
                crate::platform::open_url(&h.url);
            } else {
                open_project_with(&a, &h.id, Some(&h));
            }
        }
    });
    let weak = app.as_weak();
    s.on_install_hit(move |i| {
        let Some(a) = weak.upgrade() else { return };
        if let Some(h) = HITS.with(|h| h.borrow().get(i as usize).cloned()) {
            start_install(&a, pending_of(&h));
        }
    });
    let weak = app.as_weak();
    s.on_cat_toggle(move |k| {
        let Some(a) = weak.upgrade() else { return };
        CATS.with(|c| {
            let mut c = c.borrow_mut();
            if !c.remove(k.as_str()) {
                c.insert(k.to_string());
            }
        });
        render_groups(&a);
        a.set_br_page(1);
        a.invoke_br_search();
    });
    let weak = app.as_weak();
    s.on_group_toggle(move |k| {
        let Some(a) = weak.upgrade() else { return };
        CLOSED.with(|c| {
            let mut c = c.borrow_mut();
            if !c.remove(k.as_str()) {
                c.insert(k.to_string());
            }
        });
        render_groups(&a);
    });
    let weak = app.as_weak();
    s.on_env_changed(move || {
        if let Some(a) = weak.upgrade() {
            a.set_br_page(1);
            a.invoke_br_search();
        }
    });
    let weak = app.as_weak();
    s.on_snapshots_changed(move || {
        if let Some(a) = weak.upgrade() {
            render_versions(&a);
        }
    });
    let weak = app.as_weak();
    s.on_reset(move || {
        let Some(a) = weak.upgrade() else { return };
        if TARGET.with(|t| t.borrow().is_none()) {
            a.set_br_version("".into());
            a.set_br_loader("".into());
        }
        st(&a).set_env("all".into());
        CATS.with(|c| c.borrow_mut().clear());
        render_groups(&a);
        a.set_br_page(1);
        a.invoke_br_search();
    });
    let weak = app.as_weak();
    s.on_leave_target(move || {
        if let Some(a) = weak.upgrade() {
            leave_target(&a);
        }
    });
    let weak = app.as_weak();
    s.on_retry(move || {
        if let Some(a) = weak.upgrade() {
            a.invoke_br_search();
        }
    });
    let weak = app.as_weak();
    s.on_open_settings(move || {
        if let Some(a) = weak.upgrade() {
            a.set_page(7);
        }
    });
    if let Some(h) = svc_opt {
        s.set_has_cf(west_core::commands::security::secret_status(h.state).curseforge);
        s.set_tags_loading(true);
        h.tags();
        let weak = app.as_weak();
        let h2 = h.clone();
        app.on_br_search(move || {
            let Some(a) = weak.upgrade() else { return };
            refresh_search(&a);
            if a.get_br_kind() == "cf" && !st(&a).get_has_cf() {
                show(&a, &[], 0, None);
                return;
            }
            h2.browse(query(&a));
        });
        LAST_KIND.with(|l| *l.borrow_mut() = app.get_br_kind().to_string());
        h.browse(query(app));
    }
}

// ───────────── önizleme ─────────────

pub fn shot(app: &App, overlay: &str) {
    let demo_hit = ContentHit {
        source: Source::Modrinth, id: "AANobbMI".into(), slug: "sodium".into(), title: "Sodium".into(), description: "Modern rendering engine and client-side optimization mod for Minecraft.".into(),
        author: "jellysquid3".into(), icon: None, downloads: 98_000_000, kind: Kind::Mod, categories: vec![], url: "https://modrinth.com/mod/sodium".into(), also_on: None,
        client_side: None, server_side: None, versions: vec!["1.20.1".into(), "1.21.4".into()], loaders: vec!["fabric".into(), "neoforge".into()], updated: None, gallery: vec![],
    };
    match overlay {
        "project" => {
            open_project_with(app, "AANobbMI", Some(&demo_hit));
            let body = "# Sodium\n\nSodium is a **powerful rendering engine** for Minecraft which improves frame rates and reduces micro-stutter, while fixing many graphical issues.\n\n![banner](https://example.com/x.png)\n\n## Features\n\n- Up to 3x faster chunk rendering\n- Better memory use\n- Lower GPU load\n\n> Sodium requires the Fabric Loader.\n\nRead the [documentation](https://github.com/CaffeineMC/sodium) for installation.\n\n```\nmods/sodium-fabric.jar\n```\n";
            let p = serde_json::json!({
                "id": "AANobbMI", "slug": "sodium", "title": "Sodium", "description": "The fastest and most compatible rendering optimization mod for Minecraft.",
                "body": body, "project_type": "mod", "downloads": 98_000_000u64, "followers": 54_000u64, "updated": "2026-11-28T10:00:00Z", "ownerName": "jellysquid3",
                "game_versions": ["1.20.1", "1.21", "1.21.4"], "loaders": ["fabric", "neoforge"],
                "source_url": "https://github.com/CaffeineMC/sodium", "issues_url": "https://github.com/CaffeineMC/sodium/issues", "discord_url": "https://discord.gg/x", "gallery": []
            });
            let v = serde_json::json!([
                {"id": "a", "name": "Sodium 0.6.1", "version_number": "mc1.21.4-0.6.1", "loaders": ["fabric", "neoforge"], "game_versions": ["1.21.4"], "date_published": "2026-11-20T00:00:00Z", "downloads": 1_200_000u64, "version_type": "release"},
                {"id": "b", "name": "Sodium 0.6.0", "version_number": "mc1.21.1-0.6.0", "loaders": ["fabric"], "game_versions": ["1.21", "1.21.1"], "date_published": "2026-10-02T00:00:00Z", "downloads": 3_400_000u64, "version_type": "release"},
                {"id": "c", "name": "Sodium 0.6.2-beta", "version_number": "0.6.2-beta.1", "loaders": ["fabric"], "game_versions": ["1.21.4"], "date_published": "2026-11-25T00:00:00Z", "downloads": 20_000u64, "version_type": "beta"}
            ]);
            fill_project(app, &p, &v);
            if std::env::var("WEST_PROJ_TAB").is_ok() {
                app.global::<ProjectState>().set_tab(std::env::var("WEST_PROJ_TAB").unwrap_or_default().into());
            }
        }
        "picker" => {
            let row = |n: &str, sub: &str, ok: bool, why: &str| PickRow {
                id: n.into(), name: n.into(), sub: sub.into(), ok, reason: why.into(),
                color: crate::data::hsl((crate::data::hash(n) % 360) as f32, 0.55, 0.45), letter: n.chars().next().map(|c| c.to_string()).unwrap_or_default().into(),
            };
            let s = app.global::<PickerState>();
            s.set_title(trf("{0} için instance seç", &[&"Sodium"]).into());
            s.set_sub(tr("Uyumlu instance'lar önce gelir").into());
            s.set_items(ModelRc::new(VecModel::from(vec![
                row("Survival 1.21", "Fabric 1.21.4", true, ""),
                row("Teknik sunucu", "NeoForge 1.21.4", true, ""),
                row("Eski dünya", "Forge 1.12.2", false, &trf("Minecraft {0} desteklenmiyor", &[&"1.12.2"])),
                row("Saf Minecraft", "Vanilla 1.21.4", false, &tr("Vanilla instance'a mod kurulamaz")),
            ])));
            s.set_open(true);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_blocks() {
        let b = markdown("# Başlık\n\nMerhaba **dünya** metni\n\n![x](http://a/b.png)\n\n- bir\n- iki\n\n**Tamamen kalın**\n\n[Belgeler](https://x.y)\n\n> alıntı\n\n```\nkod\n```\n\n<div>html</div>\n");
        let kinds: Vec<i32> = b.iter().map(|x| x.0).collect();
        assert_eq!(kinds, vec![1, 0, 4, 4, 7, 0, 6, 5]);
        assert_eq!(b[0].1, "Başlık");
        assert_eq!(b[2].1, "•  bir");
        assert_eq!(b[5].2, "https://x.y");
        assert!(b[1].2.is_empty());
        assert!(b.iter().all(|x| !x.1.contains("png")));
    }

    #[test]
    fn small_helpers() {
        assert_eq!(count(1_500_000), "1.5 Mn");
        assert_eq!(count(2_300), "2 B");
        assert_eq!(date("2024-05-01T12:00:00Z"), "2024-05-01");
        assert_eq!(pretty("performance-impact"), "Performance impact");
        let v: Vec<String> = ["1.20.1", "1.21.4", "24w01a"].iter().map(|s| s.to_string()).collect();
        assert_eq!(version_range(&v).as_deref(), Some("1.20.1 – 1.21.4"));
        assert_eq!(version_range(&["1.21".to_string()]).as_deref(), Some("1.21"));
        assert_eq!(version_range(&["24w01a".to_string()]), None);
    }
}

#[cfg(test)]
mod icon_cache_tests {
    use super::*;

    #[test]
    fn icon_cache_is_capped_and_drops_oldest() {
        let mut c = IconCache::default();
        for i in 0..(IconCache::CAP + 50) {
            c.insert(format!("https://x/{i}"), Image::default());
        }
        assert_eq!(c.map.len(), IconCache::CAP);
        assert!(!c.contains_key("https://x/0"));
        assert!(c.contains_key(&format!("https://x/{}", IconCache::CAP + 49)));
    }
}
