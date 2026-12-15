//! Galeri sayfası ve ışık kutusu: ekran görüntüleri güne göre gruplanır; seçim, süzgeç, eylemler, tam boy görüntüleme.

use crate::i18n::{tr, trf};
use crate::ui_util;
use crate::{App, GalleryState, LightboxState, Services, ShotGroup, ShotItem};
use chrono::{Datelike, Local, NaiveDate};
use slint::{ComponentHandle as _, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::cell::RefCell;
use std::sync::Mutex;
use std::time::Duration;
use west_core::paths::Paths;

#[derive(Clone, Default)]
pub struct Shot {
    pub path: String,
    pub file: String,
    pub meta: String,
    pub day: String,
    /// Gün etiketi dil değişince yeniden üretilebilsin diye tarih de tutulur
    pub date: Option<NaiveDate>,
    pub edited: bool,
    /// Küçük resim boyutu; küçük resim henüz yoksa 0
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub iid: String,
    pub iname: String,
    pub time: String,
    pub size_s: String,
}

pub static SHOTS: Mutex<Vec<Shot>> = Mutex::new(Vec::new());

const MAX_SHOTS: usize = 150;

#[derive(Default)]
struct Ui {
    /// Seçili yollar (seçim sırasıyla)
    sel: Vec<String>,
    anchor: Option<String>,
    /// Işık kutusunda gösterilen dosya
    view: Option<String>,
    svc: Option<Services>,
    timer: slint::Timer,
}

thread_local! {
    static UI: RefCell<Ui> = RefCell::new(Ui::default());
}

fn svc() -> Option<Services> {
    UI.with(|u| u.borrow().svc.clone())
}

fn bytes(n: u64) -> String {
    if n >= 1 << 20 { format!("{:.1} MB", n as f64 / 1048576.0) } else { format!("{} KB", (n / 1024).max(1)) }
}

fn day_label(d: NaiveDate) -> String {
    let today = Local::now().date_naive();
    match (today - d).num_days() {
        0 => tr("Bugün"),
        1 => tr("Dün"),
        _ => {
            let ay = [tr("Ocak"), tr("Şubat"), tr("Mart"), tr("Nisan"), tr("Mayıs"), tr("Haziran"), tr("Temmuz"), tr("Ağustos"), tr("Eylül"), tr("Ekim"), tr("Kasım"), tr("Aralık")];
            format!("{} {} {}", d.day(), ay[d.month0() as usize], d.year())
        }
    }
}

/// Küçük resmi 360 piksel genişliğe indirip ham RGBA olarak okur
fn decode_thumb(path: &str) -> Option<(u32, u32, Vec<u8>)> {
    let img = image::open(path).ok()?;
    let img = if img.width() > 360 { img.resize(360, (360 * img.height() / img.width().max(1)).max(1), image::imageops::FilterType::Triangle) } else { img };
    let rgba = img.to_rgba8();
    Some((rgba.width(), rgba.height(), rgba.into_raw()))
}

/// Diskten okur (arka plan iş parçacığında çağrılır). Küçük resmi olmayanlar boş görselle gelir; yolları ikinci değerde döner.
pub fn load() -> (Vec<Shot>, Vec<String>) {
    let paths = Paths::new(Paths::default_root());
    let mut list = west_core::screenshots::list(&paths, None).unwrap_or_default();
    list.sort_by(|a, b| b.modified.cmp(&a.modified));
    list.truncate(MAX_SHOTS);
    let mut missing = Vec::new();
    let shots = list
        .into_iter()
        .map(|s| {
            let thumb = s.thumb.as_deref().and_then(decode_thumb);
            if thumb.is_none() {
                missing.push(s.path.clone());
            }
            let (w, h, rgba) = thumb.unwrap_or_default();
            let local = s.modified.with_timezone(&Local);
            let time = local.format("%H:%M").to_string();
            let size_s = bytes(s.size);
            Shot {
                day: day_label(local.date_naive()),
                date: Some(local.date_naive()),
                meta: [s.instance_name.clone(), time.clone(), size_s.clone()].join(" · "),
                path: s.path,
                file: s.file,
                edited: s.edited,
                w,
                h,
                rgba,
                iid: s.instance_id,
                iname: s.instance_name,
                time,
                size_s,
            }
        })
        .collect();
    (shots, missing)
}

fn img(s: &Shot) -> Image {
    if s.w == 0 || s.h == 0 {
        return Image::default();
    }
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(s.w, s.h);
    b.make_mut_bytes().copy_from_slice(&s.rgba);
    Image::from_rgba8(b)
}

fn matches(s: &Shot, q: &str, inst: &str) -> bool {
    (inst.is_empty() || s.iid == inst) && (q.is_empty() || s.file.to_lowercase().contains(q) || s.meta.to_lowercase().contains(q))
}

fn query(app: &App) -> (String, String) {
    (app.get_gal_query().trim().to_lowercase(), app.global::<GalleryState>().get_instance().to_string())
}

/// Süzgece uyan yollar, ekrandaki sırayla
fn visible(app: &App) -> Vec<String> {
    let (q, inst) = query(app);
    SHOTS.lock().unwrap().iter().filter(|s| matches(s, &q, &inst)).map(|s| s.path.clone()).collect()
}

fn find(path: &str) -> Option<Shot> {
    SHOTS.lock().unwrap().iter().find(|s| s.path == path).cloned()
}

pub fn push(app: &App) {
    let (q, mut inst) = query(app);
    let gs = app.global::<GalleryState>();
    let shots = SHOTS.lock().unwrap();

    // instance çipleri (yalnızca birden fazla instance'ta görüntü varsa)
    let mut chips: Vec<(String, String, i32)> = Vec::new();
    for s in shots.iter() {
        match chips.iter_mut().find(|c| c.0 == s.iid) {
            Some(c) => c.2 += 1,
            None => chips.push((s.iid.clone(), s.iname.clone(), 1)),
        }
    }
    if !inst.is_empty() && !chips.iter().any(|c| c.0 == inst) {
        inst.clear();
        gs.set_instance("".into());
    }
    chips.sort_by(|a, b| b.2.cmp(&a.2));
    let mut items: Vec<crate::ChipItem> = Vec::new();
    if chips.len() > 1 {
        items.push(crate::ChipItem { key: "".into(), label: tr("Tüm instance'lar").into(), count: shots.len() as i32 });
        let mut shown: Vec<&(String, String, i32)> = chips.iter().take(5).collect();
        if !inst.is_empty() && !shown.iter().any(|c| c.0 == inst) {
            if let Some(c) = chips.iter().find(|c| c.0 == inst) {
                shown.pop();
                shown.push(c);
            }
        }
        for c in shown {
            items.push(crate::ChipItem { key: c.0.clone().into(), label: c.1.clone().into(), count: c.2 });
        }
    }
    gs.set_instances(ModelRc::new(VecModel::from(items)));

    // seçimi, artık var olmayan dosyalardan arındır
    UI.with(|u| {
        let mut u = u.borrow_mut();
        u.sel.retain(|p| shots.iter().any(|s| &s.path == p));
        gs.set_sel_count(u.sel.len() as i32);
    });

    let mut groups: Vec<(String, Vec<ShotItem>)> = Vec::new();
    let mut total = 0;
    let mut in_inst = 0;
    UI.with(|u| {
        let u = u.borrow();
        for s in shots.iter().filter(|s| inst.is_empty() || s.iid == inst) {
            in_inst += 1;
            if !matches(s, &q, &inst) {
                continue;
            }
            total += 1;
            let item = ShotItem { path: s.path.clone().into(), file: s.file.clone().into(), meta: s.meta.clone().into(), edited: s.edited, sel: u.sel.contains(&s.path), thumb: img(s) };
            let day = s.date.map(day_label).unwrap_or_else(|| s.day.clone());
            match groups.last_mut() {
                Some((d, v)) if *d == day => v.push(item),
                _ => groups.push((day, vec![item])),
            }
        }
    });
    drop(shots);
    app.set_gal_total(total);
    app.set_gal_all(in_inst);
    let g: Vec<ShotGroup> = groups.into_iter().map(|(d, v)| ShotGroup { day: d.into(), count: v.len() as i32, items: ModelRc::new(VecModel::from(v)) }).collect();
    app.set_gal_groups(ModelRc::new(VecModel::from(g)));
    crate::home::refresh_shots(app);
}

/// Art arda gelen küçük resim olaylarında sayfayı tek seferde yeniler
fn schedule_push(app: &App) {
    let weak = app.as_weak();
    UI.with(|u| {
        let u = u.borrow();
        if u.timer.running() {
            return;
        }
        u.timer.start(slint::TimerMode::SingleShot, Duration::from_millis(160), move || {
            if let Some(a) = weak.upgrade() {
                push(&a);
            }
        });
    });
}

static REFRESH_GEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
/// Bir yenileme sürerken gelen istekler birleştirilir: bitince tek bir yenileme daha yapılır
static REFRESH_BUSY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static REFRESH_AGAIN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn refresh(app: slint::Weak<App>) {
    use std::sync::atomic::Ordering::SeqCst;
    if REFRESH_BUSY.swap(true, SeqCst) {
        REFRESH_AGAIN.store(true, SeqCst);
        return;
    }
    let my = REFRESH_GEN.fetch_add(1, SeqCst) + 1;
    let svc = svc();
    if let Some(a) = app.upgrade() {
        a.global::<GalleryState>().set_loading(true);
    }
    std::thread::spawn(move || {
        let (shots, missing) = load();
        if let Some(s) = &svc {
            s.gallery_thumbs(missing);
        }
        let again = app.clone();
        let sent = app.upgrade_in_event_loop(move |a| {
            if REFRESH_GEN.load(SeqCst) == my {
                *SHOTS.lock().unwrap() = shots;
                a.global::<GalleryState>().set_loading(false);
                push(&a);
            }
            REFRESH_BUSY.store(false, SeqCst);
            if REFRESH_AGAIN.swap(false, SeqCst) {
                refresh(again);
            }
        });
        if sent.is_err() {
            REFRESH_BUSY.store(false, SeqCst);
        }
    });
}

fn open_dir(dir: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}

/// Dosyayı klasöründe göster (mümkünse seçili olarak)
fn reveal(path: &str) {
    let p = std::path::Path::new(path);
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(format!("/select,{path}")).spawn();
        return;
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").args(["-R", path]).spawn();
        return;
    }
    #[allow(unreachable_code)]
    if let Some(d) = p.parent() {
        open_dir(d);
    }
}

/// Seçili instance'ın ekran görüntüleri klasörü; yoksa tüm instance'ların klasörü
pub fn open_folder(app: &App) {
    let inst = app.global::<GalleryState>().get_instance().to_string();
    match (inst.is_empty(), svc()) {
        (false, Some(s)) => open_dir(&s.gallery_folder(&inst)),
        _ => open_dir(&Paths::default_root().join("instances")),
    }
}

// ---- seçim ve eylemler ----

fn toggle(app: &App, path: &str) {
    UI.with(|u| {
        let mut u = u.borrow_mut();
        if let Some(i) = u.sel.iter().position(|p| p == path) {
            u.sel.remove(i);
        } else {
            u.sel.push(path.to_string());
        }
        u.anchor = Some(path.to_string());
    });
    push(app);
}

fn on_card(app: &App, path: &str, ctrl: bool, shift: bool) {
    let has_sel = UI.with(|u| !u.borrow().sel.is_empty());
    if shift {
        let list = visible(app);
        let anchor = UI.with(|u| u.borrow().anchor.clone()).and_then(|a| list.iter().position(|p| *p == a));
        let to = list.iter().position(|p| p == path);
        if let Some(to) = to {
            let from = anchor.unwrap_or(to);
            let (a, b) = (from.min(to), from.max(to));
            UI.with(|u| {
                let mut u = u.borrow_mut();
                for p in &list[a..=b] {
                    if !u.sel.contains(p) {
                        u.sel.push(p.clone());
                    }
                }
                if anchor.is_none() {
                    u.anchor = Some(path.to_string());
                }
            });
            push(app);
        }
    } else if ctrl || has_sel {
        toggle(app, path);
    } else {
        open_view(app, path);
    }
}

fn act(app: &App, kind: &str, path: &str) {
    let Some(svc) = svc() else { return };
    let Some(shot) = find(path) else { return };
    match kind {
        "edit" => {
            close_view(app);
            crate::photo::open(app, path);
        }
        "copy" => svc.gallery_copy(path.to_string()),
        "share" => {
            if app.global::<GalleryState>().get_sharing().is_empty() {
                app.global::<GalleryState>().set_sharing(path.into());
                app.global::<LightboxState>().set_sharing(true);
                svc.gallery_share(path.to_string());
            }
        }
        "export" => {
            let p = path.to_string();
            ui_util::save_file(&shot.file, &tr("Görüntü"), &["png", "jpg"], move |dest| {
                if let Some(d) = dest {
                    svc.gallery_export(vec![p], d);
                }
            });
        }
        "reveal" => reveal(path),
        "delete" => delete(app, vec![path.to_string()]),
        _ => {}
    }
}

fn delete(app: &App, paths: Vec<String>) {
    let Some(svc) = svc() else { return };
    let body = if paths.len() == 1 {
        trf("{0} çöp kutusuna taşınsın mı?", &[&find(&paths[0]).map(|s| s.file).unwrap_or_default()])
    } else {
        trf("{0} ekran görüntüsü çöp kutusuna taşınsın mı?", &[&paths.len()])
    };
    ui_util::confirm(app, &tr("Sil"), &body, &tr("Sil"), true, move |yes| {
        if yes {
            svc.gallery_delete(paths);
        }
    });
}

fn bulk(app: &App, kind: &str) {
    let sel = UI.with(|u| u.borrow().sel.clone());
    match kind {
        "clear" => {
            UI.with(|u| {
                let mut u = u.borrow_mut();
                u.sel.clear();
                u.anchor = None;
            });
            push(app);
        }
        "delete" if !sel.is_empty() => delete(app, sel),
        "export" if !sel.is_empty() => {
            let Some(svc) = svc() else { return };
            ui_util::pick_folder(move |dest| {
                if let Some(d) = dest {
                    svc.gallery_export(sel, d);
                }
            });
        }
        _ => {}
    }
}

// ---- eylem sonuçları ----

pub fn done_copy(app: &App, r: Result<(), String>) {
    match r {
        Ok(()) => ui_util::toast(app, "ok", &tr("Panoya kopyalandı")),
        Err(e) => ui_util::toast(app, "error", &e),
    }
}

pub fn done_share(app: &App, _path: &str, r: Result<String, String>) {
    app.global::<GalleryState>().set_sharing("".into());
    app.global::<LightboxState>().set_sharing(false);
    match r {
        Ok(link) => ui_util::toast(app, "ok", &trf("Bağlantı panoya kopyalandı: {0}", &[&link])),
        Err(e) => ui_util::toast(app, "error", &e),
    }
}

pub fn done_export(app: &App, n: usize, err: Option<String>) {
    match err {
        Some(e) if n == 0 => ui_util::toast(app, "error", &e),
        Some(e) => ui_util::toast(app, "error", &format!("{} ({n})", e)),
        None => ui_util::toast(app, "ok", &trf("{0} görüntü dışa aktarıldı", &[&n])),
    }
}

pub fn done_delete(app: &App, ok: Vec<String>, err: Option<String>) {
    if let Some(e) = err {
        ui_util::toast(app, "error", &e);
    }
    if ok.is_empty() {
        return;
    }
    // ışık kutusu silinen dosyadaysa komşuya geç
    let view = UI.with(|u| u.borrow().view.clone());
    let next = view.filter(|v| ok.contains(v)).map(|v| {
        let list = visible(app);
        let i = list.iter().position(|p| *p == v).unwrap_or(0);
        list.iter().skip(i + 1).chain(list.iter().take(i).rev()).find(|p| !ok.contains(p)).cloned()
    });
    SHOTS.lock().unwrap().retain(|s| !ok.contains(&s.path));
    UI.with(|u| u.borrow_mut().sel.retain(|p| !ok.contains(p)));
    push(app);
    match next {
        Some(Some(p)) => open_view(app, &p),
        Some(None) => close_view(app),
        None => {}
    }
    ui_util::toast(app, "ok", &trf("{0} görüntü çöp kutusuna taşındı", &[&ok.len()]));
}

// ---- ışık kutusu ----

fn set_view_meta(app: &App, s: &Shot) {
    let list = visible(app);
    let pos = list.iter().position(|p| *p == s.path).map(|i| format!("{}/{}", i + 1, list.len()));
    let day = s.date.map(day_label).unwrap_or_else(|| s.day.clone());
    let parts = [Some(s.iname.clone()), Some(format!("{day} {}", s.time)), Some(s.size_s.clone()), pos];
    let lb = app.global::<LightboxState>();
    lb.set_file(s.file.clone().into());
    lb.set_meta(parts.into_iter().flatten().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(" · ").into());
}

fn open_view(app: &App, path: &str) {
    let Some(shot) = find(path) else { return };
    UI.with(|u| u.borrow_mut().view = Some(path.to_string()));
    let lb = app.global::<LightboxState>();
    set_view_meta(app, &shot);
    lb.set_image(img(&shot)); // tam boy gelene kadar küçük resim
    lb.set_open(true);
    if svc().is_none() {
        lb.set_loading(false);
        lb.set_image(demo_image(shot.path.trim_start_matches('p').parse().unwrap_or(0), 1280, 720));
        return;
    }
    lb.set_loading(true);
    let (weak, p) = (app.as_weak(), path.to_string());
    std::thread::spawn(move || {
        let r = image::open(&p).map(|i| {
            let i = if i.width() > 2560 || i.height() > 1600 { i.resize(2560, 1600, image::imageops::FilterType::Triangle) } else { i };
            let r = i.to_rgba8();
            SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(r.as_raw(), r.width(), r.height())
        });
        let _ = weak.upgrade_in_event_loop(move |a| {
            if UI.with(|u| u.borrow().view.as_deref() != Some(p.as_str())) {
                return; // bu arada başka görüntüye geçildi ya da kapandı
            }
            let lb = a.global::<LightboxState>();
            lb.set_loading(false);
            match r {
                Ok(b) => lb.set_image(Image::from_rgba8(b)),
                Err(e) => ui_util::toast(&a, "error", &trf("görüntü açılamadı: {0}", &[&e])),
            }
        });
    });
}

fn close_view(app: &App) {
    UI.with(|u| u.borrow_mut().view = None);
    let lb = app.global::<LightboxState>();
    lb.set_open(false);
    lb.set_image(Image::default());
    lb.set_loading(false);
}

fn step(app: &App, d: i32) {
    let Some(cur) = UI.with(|u| u.borrow().view.clone()) else { return };
    let list = visible(app);
    if list.is_empty() {
        return;
    }
    let i = list.iter().position(|p| *p == cur).unwrap_or(0) as i32;
    let n = list.len() as i32;
    let next = list[((i + d).rem_euclid(n)) as usize].clone();
    open_view(app, &next);
}

/// Işık kutusu açıkken tuş; true = tüketildi
pub fn key(app: &App, text: &str, _ctrl: bool, _shift: bool) -> bool {
    match text {
        "\u{1b}" => close_view(app),
        "\u{f702}" => step(app, -1),
        "\u{f703}" => step(app, 1),
        "\u{7f}" => {
            if let Some(p) = UI.with(|u| u.borrow().view.clone()) {
                delete(app, vec![p]);
            }
        }
        _ => return false,
    }
    true
}

// ---- olaylar ----

/// `screenshot-thumb` ve `screenshot-taken` olayları
pub fn on_event(app: &App, event: &str, payload: serde_json::Value) {
    match event {
        "screenshot-thumb" => {
            let (Some(path), Some(thumb)) = (payload["path"].as_str().map(String::from), payload["thumb"].as_str().map(String::from)) else { return };
            let weak = app.as_weak();
            std::thread::spawn(move || {
                let Some((w, h, rgba)) = decode_thumb(&thumb) else { return };
                let _ = weak.upgrade_in_event_loop(move |a| {
                    if let Some(s) = SHOTS.lock().unwrap().iter_mut().find(|s| s.path == path) {
                        (s.w, s.h, s.rgba) = (w, h, rgba);
                    }
                    schedule_push(&a);
                });
            });
        }
        "screenshot-taken" => {
            refresh(app.as_weak());
            ui_util::toast(app, "info", &tr("Yeni ekran görüntüsü"));
        }
        _ => {}
    }
}

// ---- bağlantılar ----

pub fn wire(app: &App, svc: Option<Services>) {
    UI.with(|u| u.borrow_mut().svc = svc.clone());
    let weak = app.as_weak();
    app.on_gal_changed(move || {
        if let Some(a) = weak.upgrade() {
            push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_gal_refresh(move || refresh(weak.clone()));
    let weak = app.as_weak();
    app.on_gal_open_folder(move || {
        if let Some(a) = weak.upgrade() {
            open_folder(&a);
        }
    });
    let gs = app.global::<GalleryState>();
    let weak = app.as_weak();
    gs.on_card(move |p, ctrl, shift| {
        if let Some(a) = weak.upgrade() {
            on_card(&a, &p, ctrl, shift);
        }
    });
    let weak = app.as_weak();
    gs.on_select(move |p| {
        if let Some(a) = weak.upgrade() {
            toggle(&a, &p);
        }
    });
    let weak = app.as_weak();
    gs.on_act(move |k, p| {
        if let Some(a) = weak.upgrade() {
            act(&a, &k, &p);
        }
    });
    let weak = app.as_weak();
    gs.on_bulk(move |k| {
        if let Some(a) = weak.upgrade() {
            bulk(&a, &k);
        }
    });
    let weak = app.as_weak();
    gs.on_pick(move |k| {
        if let Some(a) = weak.upgrade() {
            a.global::<GalleryState>().set_instance(k);
            push(&a);
        }
    });
    let lb = app.global::<LightboxState>();
    let weak = app.as_weak();
    lb.on_close(move || {
        if let Some(a) = weak.upgrade() {
            close_view(&a);
        }
    });
    let weak = app.as_weak();
    lb.on_step(move |d| {
        if let Some(a) = weak.upgrade() {
            step(&a, d);
        }
    });
    let weak = app.as_weak();
    lb.on_act(move |k| {
        let Some(a) = weak.upgrade() else { return };
        if let Some(p) = UI.with(|u| u.borrow().view.clone()) {
            act(&a, &k, &p);
        }
    });
    if svc.is_some() {
        refresh(app.as_weak());
    }
}

// ---- örnek veri (başsız önizleme) ----

fn scene(i: usize, w: u32, h: u32) -> Vec<u8> {
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let t = y as f32 / h as f32;
            let r = (70.0 + 150.0 * t) as u8 + (i as u8 * 6);
            let g = (90.0 + 40.0 * t) as u8;
            let b = (200.0 - 120.0 * t) as u8;
            let hill = (((x as f32 / w as f32 * 8.0) + i as f32).sin() * 0.07 * h as f32 + 0.66 * h as f32) as u32;
            if y > hill { rgba.extend_from_slice(&[40, 110 + (i as u8 * 8), 50, 255]) } else { rgba.extend_from_slice(&[r, g, b, 255]) }
        }
    }
    rgba
}

fn demo_image(i: usize, w: u32, h: u32) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&scene(i, w, h), w, h))
}

pub fn demo_shots() -> Vec<Shot> {
    (0..7)
        .map(|i| {
            let (w, h) = (320u32, 180u32);
            let (iid, iname) = if i % 3 == 2 { ("b", "Vanilla 1.21") } else { ("a", "Fabric 26.2") };
            let time = format!("21:4{i}");
            let size_s = "1.2 MB".to_string();
            Shot {
                path: format!("p{i}"),
                file: format!("2026-12-1{}_21.4{}.png", i % 9, i),
                meta: format!("{iname} · {time} · {size_s}"),
                day: String::new(),
                date: Some(Local::now().date_naive() - chrono::Duration::days(if i < 4 { 0 } else { 1 })),
                edited: i == 2,
                w,
                h,
                rgba: scene(i, w, h),
                iid: iid.into(),
                iname: iname.into(),
                time,
                size_s,
            }
        })
        .collect()
}

pub fn demo(app: &App) {
    *SHOTS.lock().unwrap() = demo_shots();
    // WEST_GAL_SEL=1: iki kartı seçili göster (önizleme)
    if std::env::var("WEST_GAL_SEL").is_ok() {
        UI.with(|u| u.borrow_mut().sel = vec!["p1".into(), "p3".into()]);
    }
    push(app);
}

pub fn shot(app: &App, _overlay: &str) {
    open_view(app, "p1");
}
