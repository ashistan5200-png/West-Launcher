//! Ana sayfa: selamlama, kaldığın dünyalar, sunucular, hafta, son oturum, haberler, ekran görüntüleri ve öne çıkan modpack'ler.
//! Kartların yerleşimi (sütun ataması ve y kaydırmaları) burada hesaplanır ve `HomeState.slots` ile arayüze verilir; kullanıcı
//! sırayı ve görünürlüğü "Düzenle" kipinde değiştirir, `prefs` içinde `home.layout` olarak saklanır.

use crate::i18n::{tr, trf};
use crate::{App, HomeCardSlot, HomeChip, HomeRow, HomeState, Services};
use chrono::{Datelike, Local, Timelike};
use slint::{ComponentHandle as _, Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use west_core::paths::Paths;

fn row(title: &str, sub: &str, key: &str) -> HomeRow {
    let hue = (crate::data::hash(title) % 360) as f32;
    HomeRow {
        title: title.into(),
        sub: sub.into(),
        letter: title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
        color: crate::data::hsl(hue, 0.5, 0.42),
        key: key.into(),
    }
}

// ───────────── yerleşim (masonry) ─────────────

pub const IDS: [&str; 7] = ["worlds", "servers", "week", "perf", "news", "shots", "packs"];
pub const GAP: f32 = 16.0;
/// Kart kimliği ve görünür mü
pub type Layout = Vec<(String, bool)>;

pub fn default_layout() -> Layout {
    IDS.iter().map(|i| (i.to_string(), true)).collect()
}

/// Kayıtlı yerleşimi temizler: bilinmeyen ve tekrar eden kimlikleri atar, eksikleri sona ekler
pub fn sanitize(l: Layout) -> Layout {
    let mut out: Layout = Vec::new();
    for (id, v) in l {
        if IDS.contains(&id.as_str()) && !out.iter().any(|(i, _)| *i == id) {
            out.push((id, v));
        }
    }
    for id in IDS {
        if !out.iter().any(|(i, _)| i == id) {
            out.push((id.to_string(), true));
        }
    }
    out
}

/// Görünen komşusuyla yer değiştirir (dir: -1 öne, 1 sona)
pub fn move_card(l: &mut Layout, id: &str, dir: i32) {
    let vis: Vec<usize> = l.iter().enumerate().filter(|(_, (_, v))| *v).map(|(i, _)| i).collect();
    let Some(pos) = vis.iter().position(|&i| l[i].0 == id) else { return };
    let other = pos as i32 + dir;
    if other < 0 || other as usize >= vis.len() {
        return;
    }
    l.swap(vis[pos], vis[other as usize]);
}

/// Sütun sayısı: sayfa genişliğine göre
pub fn cols_for(width: f32) -> usize {
    if width >= 960.0 { 3 } else if width >= 620.0 { 2 } else { 1 }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

/// Kartları sırayla en kısa sütuna koyar (eşitlikte soldaki); (yerler, toplam yükseklik)
pub fn masonry(items: &[(String, f32)], cols: usize, col_w: f32, gap: f32) -> (Vec<Slot>, f32) {
    let cols = cols.max(1);
    let mut ys = vec![0.0f32; cols];
    let mut out = Vec::new();
    for (id, h) in items {
        let c = (0..cols).fold(0, |best, i| if ys[i] < ys[best] - 0.01 { i } else { best });
        out.push(Slot { id: id.clone(), x: c as f32 * (col_w + gap), y: ys[c], w: col_w, h: *h });
        ys[c] += h + gap;
    }
    let total = ys.iter().cloned().fold(0.0f32, f32::max);
    (out, if total > 0.0 { total - gap } else { 0.0 })
}

#[derive(Clone, Copy, Default)]
pub struct Counts {
    pub worlds: usize,
    pub servers: usize,
    pub news: usize,
    pub packs: usize,
    pub shots: usize,
    pub perf: bool,
}

fn list_h(n: usize) -> f32 {
    if n == 0 { 130.0 } else { 50.0 + n.min(4) as f32 * 58.0 + 14.0 }
}

pub fn shot_th(w: f32) -> f32 {
    (w - 48.0) / 2.0 * 9.0 / 16.0
}

pub fn card_h(id: &str, w: f32, c: &Counts) -> f32 {
    match id {
        "worlds" => list_h(c.worlds),
        "servers" => list_h(c.servers),
        "news" => list_h(c.news),
        "packs" => list_h(c.packs),
        "week" => 272.0,
        "perf" => if c.perf { 184.0 } else { 120.0 },
        "shots" => {
            if c.shots == 0 {
                120.0
            } else {
                let rows = c.shots.min(4).div_ceil(2) as f32;
                52.0 + rows * shot_th(w) + (rows - 1.0) * 8.0 + 18.0
            }
        }
        _ => 120.0,
    }
}

fn title_of(id: &str) -> String {
    match id {
        "worlds" => tr("Kaldığın dünyalar"),
        "servers" => tr("Sunucuların"),
        "week" => tr("Bu hafta"),
        "perf" => tr("Son oturum"),
        "news" => tr("Minecraft'ta yeni"),
        "shots" => tr("Son ekran görüntüleri"),
        _ => tr("Öne çıkan modpack'ler"),
    }
}

// ───────────── durum ─────────────

struct Ui {
    layout: Layout,
    width: f32,
    svc: Option<Services>,
    summary: Option<west_core::home::HomeSummary>,
    packs_started: bool,
}

thread_local! {
    static UI: RefCell<Ui> = RefCell::new(Ui {
        layout: sanitize(crate::prefs::get::<Layout>("home.layout").unwrap_or_default()),
        width: 0.0,
        svc: None,
        summary: None,
        packs_started: false,
    });
}

fn svc() -> Option<Services> {
    UI.with(|u| u.borrow().svc.clone())
}

fn save(l: &Layout) {
    crate::prefs::set("home.layout", l);
}

fn hero_id(app: &App) -> String {
    app.get_instances().row_data(0).map(|i| i.id.to_string()).unwrap_or_default()
}

/// Kartların yerlerini yeniden hesaplar ve arayüze verir
pub fn relayout(app: &App) {
    let hs = app.global::<HomeState>();
    let c = Counts {
        worlds: app.get_home_worlds().row_count(),
        servers: app.get_home_servers().row_count(),
        news: hs.get_news().row_count(),
        packs: hs.get_packs().row_count(),
        shots: hs.get_shots().row_count(),
        perf: hs.get_perf_has(),
    };
    let (layout, width) = UI.with(|u| {
        let u = u.borrow();
        (u.layout.clone(), if u.width > 0.0 { u.width } else { 1000.0 })
    });
    let canvas = (width - 12.0).max(300.0);
    let cols = cols_for(canvas);
    let col_w = (canvas - (cols as f32 - 1.0) * GAP) / cols as f32;
    let vis: Vec<&(String, bool)> = layout.iter().filter(|(_, v)| *v).collect();
    let items: Vec<(String, f32)> = vis.iter().map(|(id, _)| (id.clone(), card_h(id, col_w, &c))).collect();
    let (slots, total) = masonry(&items, cols, col_w, GAP);
    let n = slots.len();
    let model: Vec<HomeCardSlot> = slots
        .into_iter()
        .enumerate()
        .map(|(i, s)| HomeCardSlot { title: title_of(&s.id).into(), id: s.id.into(), x: s.x, y: s.y, w: s.w, h: s.h, can_prev: i > 0, can_next: i + 1 < n })
        .collect();
    hs.set_slots(ModelRc::new(VecModel::from(model)));
    hs.set_grid_h(total);
    let hidden: Vec<HomeChip> = layout.iter().filter(|(_, v)| !*v).map(|(id, _)| HomeChip { id: id.as_str().into(), title: title_of(id).into() }).collect();
    hs.set_hidden(ModelRc::new(VecModel::from(hidden)));
}

fn set_layout(app: &App, f: impl FnOnce(&mut Layout)) {
    let l = UI.with(|u| {
        let mut u = u.borrow_mut();
        f(&mut u.layout);
        u.layout.clone()
    });
    save(&l);
    relayout(app);
}

pub fn greeting() -> (String, String) {
    let now = Local::now();
    // tr-keys-begin
    let g = match now.hour() {
        5..=11 => "Günaydın",
        12..=17 => "İyi günler",
        18..=22 => "İyi akşamlar",
        _ => "İyi geceler",
    };
    // tr-keys-end
    // tr-keys-begin
    const GUN: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
    const AY: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    // tr-keys-end
    let eyebrow = format!("{} {} {}", now.day(), tr(AY[now.month0() as usize]), tr(GUN[now.weekday().num_days_from_monday() as usize])).to_uppercase();
    (tr(g), eyebrow)
}

/// Son 7 günün kısa gün adları (sonuncusu bugün)
fn week_days() -> Vec<slint::SharedString> {
    // tr-keys-begin
    const KISA: [&str; 7] = ["Pzt", "Sal", "Çar", "Per", "Cum", "Cmt", "Paz"];
    // tr-keys-end
    let today = Local::now().date_naive();
    (0..7).map(|i| tr(KISA[(today - chrono::Duration::days(6 - i)).weekday().num_days_from_monday() as usize]).into()).collect()
}

fn summary_rows(app: &App, s: &west_core::home::HomeSummary) {
    let ago = |ts: i64| crate::data::relative(Some(chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default()));
    // anahtar: "<instance>\t<katılma hedefi>" (dünya: "world:<klasör>", sunucu: adres)
    let worlds: Vec<HomeRow> = s.worlds.iter().take(4).map(|w| row(&w.folder, &format!("{} · {}", w.instance_name, ago(w.last_played)), &format!("{}\tworld:{}", w.instance_id, w.folder))).collect();
    let servers: Vec<HomeRow> = s.servers.iter().take(4).map(|v| row(if v.name.is_empty() { &v.address } else { &v.name }, &format!("{} · {}", v.instance_name, v.address), &format!("{}\t{}", v.instance_id, v.address))).collect();
    app.set_home_worlds(ModelRc::new(VecModel::from(worlds)));
    app.set_home_servers(ModelRc::new(VecModel::from(servers)));
    let max = s.week.days.iter().copied().max().unwrap_or(0).max(1) as f32;
    let bars: Vec<f32> = s.week.days.iter().map(|d| *d as f32 / max).collect();
    app.set_home_week(ModelRc::new(VecModel::from(bars)));
    app.set_home_week_total(if s.week.total == 0 { tr("Bu hafta henüz oynamadın") } else { trf("{0} oynadın", &[&crate::data::duration(s.week.total)]) }.into());
    app.set_home_week_top(s.week.top_instance.as_ref().map(|t| trf("En çok: {0}", &[t])).unwrap_or_default().into());
    app.global::<HomeState>().set_week_days(ModelRc::new(VecModel::from(week_days())));
}

pub fn apply(app: &App, s: west_core::home::HomeSummary) {
    summary_rows(app, &s);
    UI.with(|u| u.borrow_mut().summary = Some(s));
    app.set_home_loaded(true);
    relayout(app);
}

// ───────────── haberler, ekran görüntüleri, son oturum, modpack'ler ─────────────

/// `news::NOTES` içindeki ilk 3 not (haber sayfası yüklenince `news::push` çağırır)
pub fn refresh_news(app: &App) {
    let rows: Vec<HomeRow> = crate::news::NOTES
        .lock()
        .unwrap()
        .iter()
        .take(3)
        .map(|n| {
            let kind = tr(if n.release { "Sürüm" } else { "Snapshot" });
            let mut r = row(&n.title, &format!("{kind} {} · {}", n.version, crate::news::date_tr(&n.date)), &n.version);
            r.letter = kind.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into();
            r
        })
        .collect();
    app.global::<HomeState>().set_news(ModelRc::new(VecModel::from(rows)));
    relayout(app);
}

/// `gallery::SHOTS` içindeki en yeni 4 küçük resim (galeri `push` ederken çağırır)
pub fn refresh_shots(app: &App) {
    let imgs: Vec<Image> = crate::gallery::SHOTS
        .lock()
        .unwrap()
        .iter()
        .take(4)
        .map(|s| {
            if s.w == 0 || s.h == 0 || s.rgba.len() != (s.w * s.h * 4) as usize {
                return Image::default();
            }
            let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(s.w, s.h);
            b.make_mut_bytes().copy_from_slice(&s.rgba);
            Image::from_rgba8(b)
        })
        .collect();
    app.global::<HomeState>().set_shots(ModelRc::new(VecModel::from(imgs)));
    relayout(app);
}

/// Dil değişince Rust'ta üretilen metinleri yeniden basar
pub fn refresh_lang(app: &App) {
    let (g, e) = greeting();
    app.set_greeting(g.into());
    app.set_home_eyebrow(e.into());
    if let Some(s) = UI.with(|u| u.borrow().summary.clone()) {
        summary_rows(app, &s);
    }
    refresh_news(app);
}

#[derive(Default, Clone, PartialEq, Debug)]
pub struct PerfView {
    pub fps: String,
    pub low: String,
    pub stutter: String,
    pub issue: String,
    pub bad: bool,
    pub action: i32,
}

pub fn perf_view(r: &west_core::features::PerfReport) -> Option<PerfView> {
    let last = r.sessions.last()?;
    let issue = r.findings.iter().find(|f| f.tone != "ok");
    Some(PerfView {
        fps: format!("{}", last.fps_avg.round() as i64),
        low: format!("{}", last.fps_low1.round() as i64),
        stutter: last.stutters.to_string(),
        issue: issue.map(|f| f.title.clone()).unwrap_or_default(),
        bad: issue.is_some_and(|f| f.tone == "bad"),
        action: match issue.and_then(|f| f.action.as_deref()) {
            Some("fps-pack") => 1,
            Some(_) => 2,
            None => 0,
        },
    })
}

fn push_perf(app: &App, v: Option<PerfView>) {
    let hs = app.global::<HomeState>();
    let has = v.is_some();
    let v = v.unwrap_or_default();
    hs.set_perf_has(has);
    hs.set_perf_fps(v.fps.into());
    hs.set_perf_low(v.low.into());
    hs.set_perf_stutter(v.stutter.into());
    hs.set_perf_issue(v.issue.into());
    hs.set_perf_issue_bad(v.bad);
    hs.set_perf_action(v.action);
}

fn count(n: u64) -> String {
    match n {
        0..=999 => n.to_string(),
        1000..=999_999 => format!("{:.1}K", n as f64 / 1000.0),
        _ => format!("{:.1}M", n as f64 / 1_000_000.0),
    }
}

fn push_packs(app: &App, hits: &[west_core::content::ContentHit]) {
    let rows: Vec<HomeRow> = hits.iter().take(4).map(|h| row(&h.title, &format!("{} · {}", trf("{0} indirme", &[&count(h.downloads)]), h.description), &h.id)).collect();
    let hs = app.global::<HomeState>();
    hs.set_packs(ModelRc::new(VecModel::from(rows)));
    hs.set_packs_loaded(true);
    relayout(app);
}

pub fn demo(app: &App) {
    let now = chrono::Utc::now().timestamp();
    let s = west_core::home::HomeSummary {
        worlds: vec![
            west_core::home::RecentWorld { instance_id: "a".into(), instance_name: "Survival 26.2".into(), folder: "Yeni Dünya".into(), last_played: now - 3600, icon: None },
            west_core::home::RecentWorld { instance_id: "a".into(), instance_name: "Survival 26.2".into(), folder: "Köy Projesi".into(), last_played: now - 86400 * 2, icon: None },
            west_core::home::RecentWorld { instance_id: "b".into(), instance_name: "Yaratıcı Dünya".into(), folder: "Kale".into(), last_played: now - 86400 * 5, icon: None },
        ],
        servers: vec![west_core::home::SavedServer { instance_id: "a".into(), instance_name: "Survival 26.2".into(), name: "Hypixel".into(), address: "mc.hypixel.net".into(), icon: None }],
        week: west_core::home::WeekPlay { days: vec![1200, 0, 5400, 3600, 0, 9000, 2400], total: 21600, top_instance: Some("Survival 26.2".into()) },
    };
    apply(app, s);
    refresh_news(app);
    push_perf(app, Some(PerfView { fps: "112".into(), low: "41".into(), stutter: "7".into(), issue: tr("Performans modu yok"), bad: false, action: 1 }));
    let mk = |title: &str, d: &str, n: u64, id: &str| west_core::content::ContentHit {
        source: west_core::content::Source::Modrinth, id: id.into(), slug: id.into(), title: title.into(), description: d.into(), author: String::new(), icon: None, downloads: n,
        kind: west_core::content::Kind::Modpack, categories: vec![], url: String::new(), also_on: None, client_side: None, server_side: None, versions: vec![], loaders: vec![], updated: None, gallery: vec![],
    };
    push_packs(app, &[
        mk("Fabulously Optimized", "Performans ve görünüm için derlenmiş paket", 4_200_000, "p1"),
        mk("Cobblemon", "Minecraft'ta Pokémon yakala", 1_800_000, "p2"),
        mk("Better Minecraft", "Zindanlar, biyomlar ve daha fazlası", 912_000, "p3"),
        mk("Simply Optimized", "Düşük donanım için hafif paket", 640_000, "p4"),
    ]);
}

pub fn load(app: slint::Weak<App>) {
    let svc = svc();
    let hero = app.upgrade().map(|a| hero_id(&a)).unwrap_or_default();
    std::thread::spawn(move || {
        let s = west_core::home::summary(&Paths::new(Paths::default_root()));
        let perf = svc.as_ref().filter(|_| !hero.is_empty()).and_then(|v| v.home_perf(&hero)).and_then(|r| perf_view(&r));
        let _ = app.upgrade_in_event_loop(move |a| {
            apply(&a, s);
            push_perf(&a, perf);
            relayout(&a);
        });
    });
}

/// "FPS paketi": önce plan, sonra onay, sonra kurulum
fn fix_perf(app: &App) {
    let (Some(svc), hero) = (svc(), hero_id(app)) else { return };
    if hero.is_empty() {
        return;
    }
    let svc2 = svc.clone();
    let hero2 = hero.clone();
    svc.home_fps_plan(hero, move |a, r| match r {
        Err(e) => crate::ui_util::toast(a, "error", &e),
        Ok(items) => {
            let todo: Vec<_> = items.into_iter().filter(|i| i.status == "install").collect();
            if todo.is_empty() {
                crate::ui_util::toast(a, "ok", &tr("FPS paketi zaten kurulu"));
                return;
            }
            let names = todo.iter().map(|i| i.title.clone()).collect::<Vec<_>>().join(", ");
            let slugs: Vec<String> = todo.into_iter().map(|i| i.slug).collect();
            crate::ui_util::confirm(a, &tr("FPS paketi kurulsun mu?"), &trf("Şunlar kurulacak: {0}", &[&names]), &tr("Kur"), false, move |yes| {
                if yes {
                    svc2.home_fps_install(hero2, slugs, |a, r| {
                        match r {
                            Ok(n) => crate::ui_util::toast(a, "ok", &trf("{0} dosya kuruldu", &[&n])),
                            Err(e) => crate::ui_util::toast(a, "error", &e),
                        }
                        load(a.as_weak());
                    });
                }
            });
        }
    });
}

pub fn wire(app: &App, svc: Option<Services>) {
    let (g, e) = greeting();
    app.set_greeting(slint::SharedString::from(g));
    app.set_home_eyebrow(slint::SharedString::from(e));
    UI.with(|u| u.borrow_mut().svc = svc.clone());
    let hs = app.global::<HomeState>();
    let weak = app.as_weak();
    hs.on_resized({
        let weak = weak.clone();
        move |w| {
            let Some(a) = weak.upgrade() else { return };
            let changed = UI.with(|u| {
                let mut u = u.borrow_mut();
                let ch = (u.width - w).abs() > 0.5;
                u.width = w;
                ch
            });
            if changed {
                relayout(&a);
            }
        }
    });
    hs.on_move({
        let weak = weak.clone();
        move |id, dir| {
            if let Some(a) = weak.upgrade() {
                set_layout(&a, |l| move_card(l, &id, dir));
            }
        }
    });
    hs.on_hide({
        let weak = weak.clone();
        move |id| {
            if let Some(a) = weak.upgrade() {
                set_layout(&a, |l| l.iter_mut().filter(|(i, _)| *i == id.as_str()).for_each(|c| c.1 = false));
            }
        }
    });
    hs.on_show({
        let weak = weak.clone();
        move |id| {
            if let Some(a) = weak.upgrade() {
                set_layout(&a, |l| l.iter_mut().filter(|(i, _)| *i == id.as_str()).for_each(|c| c.1 = true));
            }
        }
    });
    hs.on_reset({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                set_layout(&a, |l| *l = default_layout());
            }
        }
    });
    hs.on_open_pack({
        let weak = weak.clone();
        move |id| {
            if let Some(a) = weak.upgrade() {
                crate::browse::open_project(&a, &id);
            }
        }
    });
    hs.on_fix_perf({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                fix_perf(&a);
            }
        }
    });
    hs.on_open_hero({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                let id = hero_id(&a);
                if !id.is_empty() {
                    crate::detail::open(a.as_weak(), id);
                }
            }
        }
    });
    match svc {
        Some(h) => {
            load(app.as_weak());
            app.on_play({
                let h = h.clone();
                move |id| h.play_or_stop(id.to_string())
            });
            hs.on_enter(move |key| match key.split_once('\t') {
                Some((id, join)) => h.launch(id.to_string(), Some(join.to_string())),
                None => h.play_or_stop(key.to_string()),
            });
            if !UI.with(|u| std::mem::replace(&mut u.borrow_mut().packs_started, true)) {
                if let Some(h) = svc_clone() {
                    h.home_packs(|a, hits| push_packs(a, &hits));
                }
            }
            refresh_news(app);
            refresh_shots(app);
        }
        None => {
            app.on_play(|id| println!("oyna: {id}"));
            hs.on_enter(|k| println!("gir: {k}"));
        }
    }
    relayout(app);
}

fn svc_clone() -> Option<Services> {
    svc()
}

/// `WEST_OVERLAY=homeedit`: düzenleme kipi açık, bir kart gizli
pub fn shot(app: &App, overlay: &str) {
    if overlay == "homeedit" {
        let hs = app.global::<HomeState>();
        hs.set_editing(true);
        UI.with(|u| {
            if let Some(c) = u.borrow_mut().layout.iter_mut().find(|(i, _)| i == "news") {
                c.1 = false;
            }
        });
        relayout(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(hs: &[(&str, f32)]) -> Vec<(String, f32)> {
        hs.iter().map(|(i, h)| (i.to_string(), *h)).collect()
    }

    #[test]
    fn masonry_fills_shortest_column() {
        let (s, total) = masonry(&items(&[("a", 100.0), ("b", 50.0), ("c", 80.0), ("d", 30.0), ("e", 40.0)]), 2, 200.0, 10.0);
        // a -> sol (0), b -> sağ (0), c -> sağ (60 < 110), d -> sol (110 vs 150), e -> sol (150 vs 150: eşitlikte sol)
        let pos: Vec<(f32, f32)> = s.iter().map(|x| (x.x, x.y)).collect();
        assert_eq!(pos, vec![(0.0, 0.0), (210.0, 0.0), (210.0, 60.0), (0.0, 110.0), (0.0, 150.0)]);
        assert_eq!(s[0].w, 200.0);
        assert_eq!(total, 190.0);
    }

    #[test]
    fn masonry_single_column_and_empty() {
        let (s, total) = masonry(&items(&[("a", 10.0), ("b", 20.0)]), 1, 300.0, 16.0);
        assert_eq!((s[1].x, s[1].y), (0.0, 26.0));
        assert_eq!(total, 46.0);
        assert_eq!(masonry(&[], 3, 100.0, 16.0), (vec![], 0.0));
    }

    #[test]
    fn columns_follow_width() {
        assert_eq!(cols_for(500.0), 1);
        assert_eq!(cols_for(700.0), 2);
        assert_eq!(cols_for(1300.0), 3);
    }

    #[test]
    fn layout_sanitize_and_move() {
        let l = sanitize(vec![("packs".into(), true), ("zzz".into(), true), ("packs".into(), false), ("week".into(), false)]);
        assert_eq!(l.len(), 7);
        assert_eq!(l[0], ("packs".to_string(), true));
        assert_eq!(l[1], ("week".to_string(), false));
        let mut l = default_layout();
        l[1].1 = false; // servers gizli
        move_card(&mut l, "worlds", 1); // görünen komşu: week
        assert_eq!(l.iter().map(|c| c.0.as_str()).collect::<Vec<_>>()[..3], ["week", "servers", "worlds"]);
        move_card(&mut l, "packs", 1); // son: değişmez
        assert_eq!(l[6].0, "packs");
    }

    #[test]
    fn heights() {
        let c = Counts { worlds: 3, shots: 4, perf: true, ..Default::default() };
        assert_eq!(card_h("worlds", 400.0, &c), 50.0 + 174.0 + 14.0);
        assert_eq!(card_h("servers", 400.0, &c), 130.0);
        assert!(card_h("shots", 400.0, &c) > 200.0);
    }
}
