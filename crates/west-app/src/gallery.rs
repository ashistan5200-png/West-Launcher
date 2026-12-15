//! Galeri sayfası: ekran görüntüleri güne göre gruplanır

use slint::ComponentHandle as _;
use crate::{App, ShotGroup, ShotItem, Services};
use chrono::{Local, NaiveDate};
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::sync::Mutex;
use west_core::paths::Paths;

#[derive(Clone)]
pub struct Shot {
    pub path: String,
    pub file: String,
    pub meta: String,
    pub day: String,
    pub edited: bool,
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

pub static SHOTS: Mutex<Vec<Shot>> = Mutex::new(Vec::new());

fn bytes(n: u64) -> String {
    if n >= 1 << 20 { format!("{:.1} MB", n as f64 / 1048576.0) } else { format!("{} KB", (n / 1024).max(1)) }
}

fn day_label(d: NaiveDate) -> String {
    let today = Local::now().date_naive();
    match (today - d).num_days() {
        0 => "Bugün".into(),
        1 => "Dün".into(),
        _ => {
            const AY: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
            use chrono::Datelike;
            format!("{} {} {}", d.day(), AY[d.month0() as usize], d.year())
        }
    }
}

/// Diskten okur (arka plan iş parçacığında çağrılır)
pub fn load() -> Vec<Shot> {
    let paths = Paths::new(Paths::default_root());
    let mut list = west_core::screenshots::list(&paths, None).unwrap_or_default();
    list.sort_by(|a, b| b.modified.cmp(&a.modified));
    list.truncate(120);
    list.into_iter()
        .filter_map(|s| {
            let src = s.thumb.clone().unwrap_or_else(|| s.path.clone());
            let img = image::open(&src).ok()?;
            let img = if img.width() > 360 { img.resize(360, (360 * img.height() / img.width().max(1)).max(1), image::imageops::FilterType::Triangle) } else { img };
            let rgba = img.to_rgba8();
            let local = s.modified.with_timezone(&Local);
            Some(Shot {
                day: day_label(local.date_naive()),
                meta: [s.instance_name.clone(), local.format("%H:%M").to_string(), bytes(s.size)].join(" · "),
                path: s.path,
                file: s.file,
                edited: s.edited,
                w: rgba.width(),
                h: rgba.height(),
                rgba: rgba.into_raw(),
            })
        })
        .collect()
}

fn img(s: &Shot) -> Image {
    let mut b = SharedPixelBuffer::<Rgba8Pixel>::new(s.w, s.h);
    b.make_mut_bytes().copy_from_slice(&s.rgba);
    Image::from_rgba8(b)
}

pub fn push(app: &App) {
    let shots = SHOTS.lock().unwrap().clone();
    let q = app.get_gal_query().to_lowercase();
    let mut groups: Vec<(String, Vec<ShotItem>)> = Vec::new();
    let mut total = 0;
    for s in shots.iter().filter(|s| q.is_empty() || s.file.to_lowercase().contains(&q) || s.meta.to_lowercase().contains(&q)) {
        total += 1;
        let item = ShotItem { path: s.path.clone().into(), file: s.file.clone().into(), meta: s.meta.clone().into(), edited: s.edited, thumb: img(s) };
        match groups.last_mut() {
            Some((d, v)) if *d == s.day => v.push(item),
            _ => groups.push((s.day.clone(), vec![item])),
        }
    }
    app.set_gal_total(total);
    app.set_gal_all(shots.len() as i32);
    let g: Vec<ShotGroup> = groups.into_iter().map(|(d, v)| ShotGroup { day: d.into(), count: v.len() as i32, items: ModelRc::new(VecModel::from(v)) }).collect();
    app.set_gal_groups(ModelRc::new(VecModel::from(g)));
}

pub fn refresh(app: slint::Weak<App>) {
    std::thread::spawn(move || {
        let shots = load();
        let _ = app.upgrade_in_event_loop(move |a| {
            *SHOTS.lock().unwrap() = shots;
            push(&a);
        });
    });
}

pub fn open_folder() {
    let root = Paths::default_root();
    let dir = root.join("instances");
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
}

pub fn demo_shots() -> Vec<Shot> {
    (0..7)
        .map(|i| {
            let (w, h) = (320u32, 180u32);
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                for x in 0..w {
                    let t = y as f32 / h as f32;
                    let r = (70.0 + 150.0 * t) as u8 + (i as u8 * 6);
                    let g = (90.0 + 40.0 * t) as u8;
                    let b = (200.0 - 120.0 * t) as u8;
                    let hill = ((x as f32 / 40.0 + i as f32).sin() * 12.0 + 120.0) as u32;
                    if y > hill { rgba.extend_from_slice(&[40, 110 + (i as u8 * 8), 50, 255]) } else { rgba.extend_from_slice(&[r, g, b, 255]) }
                }
            }
            Shot { path: format!("p{i}"), file: format!("2026-12-1{}_21.4{}.png", i % 9, i), meta: "Fabric 26.2 · 21:4".to_string() + &i.to_string() + " · 1.2 MB", day: if i < 4 { "Bugün".into() } else { "Dün".into() }, edited: i == 2, w, h, rgba }
        })
        .collect()
}

pub fn wire(app: &App, svc: Option<Services>) {
    let weak = app.as_weak();
    app.on_gal_changed(move || {
        if let Some(a) = weak.upgrade() {
            push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_gal_refresh(move || refresh(weak.clone()));
    app.on_gal_open_folder(open_folder);
    if svc.is_some() {
        refresh(app.as_weak());
    }
}

pub fn demo(app: &App) {
    *SHOTS.lock().unwrap() = demo_shots();
    push(app);
}

pub fn shot(_app: &App, _overlay: &str) {}

/// `screenshot-thumb` ve `screenshot-taken` olayları
pub fn on_event(_app: &App, _event: &str, _payload: serde_json::Value) {}

/// Işık kutusu açıkken tuş; true = tüketildi
pub fn key(_app: &App, _text: &str, _ctrl: bool, _shift: bool) -> bool {
    false
}
