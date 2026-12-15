//! Paket ayrıntı sayfası: genel bilgi, modlar (aç/kapa), dünyalar

use crate::{App, DetailRow, Services};
use slint::Model as _;
use slint::ComponentHandle as _;
use slint::{ModelRc, VecModel};
use west_core::content::manage;
use west_core::paths::Paths;

fn size(n: u64) -> String {
    if n >= 1 << 30 { format!("{:.1} GB", n as f64 / 1073741824.0) } else if n >= 1 << 20 { format!("{:.1} MB", n as f64 / 1048576.0) } else { format!("{} KB", (n / 1024).max(1)) }
}

pub struct Loaded {
    pub mods: Vec<DetailData>,
    pub worlds: Vec<DetailData>,
    pub resources: usize,
}

#[derive(Clone)]
pub struct DetailData {
    pub title: String,
    pub sub: String,
    pub on: bool,
    pub key: String,
}

pub fn load(id: &str) -> Loaded {
    let paths = Paths::new(Paths::default_root());
    let (dir, game) = (paths.instance_dir(id), paths.instance_game_dir(id));
    let files = manage::list(&dir, &game);
    let mods = files
        .iter()
        .filter(|f| f.kind == west_core::content::Kind::Mod)
        .map(|f| DetailData {
            title: f.title.clone(),
            sub: [f.version.clone().unwrap_or_default(), f.author.clone().unwrap_or_default(), size(f.size)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "),
            on: f.enabled,
            key: f.id.clone(),
        })
        .collect();
    let resources = files.iter().filter(|f| f.kind != west_core::content::Kind::Mod).count();
    let worlds = manage::worlds(&game)
        .into_iter()
        .map(|w| DetailData {
            sub: format!("{}{}", size(w.size), w.last_played.map(|t| format!(" · {}", crate::data::relative(chrono::DateTime::from_timestamp(t / if t > 1_000_000_000_000 { 1000 } else { 1 }, 0)))).unwrap_or_default()),
            title: w.folder.clone(),
            on: true,
            key: w.folder,
        })
        .collect();
    Loaded { mods, worlds, resources }
}

fn rows(v: Vec<DetailData>) -> ModelRc<DetailRow> {
    ModelRc::new(VecModel::from(
        v.into_iter()
            .map(|d| {
                let hue = (crate::data::hash(&d.title) % 360) as f32;
                DetailRow { title: d.title.into(), sub: d.sub.into(), on: d.on, key: d.key.into(), color: crate::data::hsl(hue, 0.5, 0.42) }
            })
            .collect::<Vec<_>>(),
    ))
}

pub fn apply(app: &App, l: Loaded) {
    app.set_det_mod_count(l.mods.len() as i32);
    app.set_det_world_count(l.worlds.len() as i32);
    app.set_det_res_count(l.resources as i32);
    app.set_det_mods(rows(l.mods));
    app.set_det_worlds(rows(l.worlds));
}

pub fn open(app: slint::Weak<App>, id: String) {
    if let Some(a) = app.upgrade() {
        let inst = a.get_lib_items().iter().find(|i| i.id == id.as_str()).or_else(|| a.get_instances().iter().find(|i| i.id == id.as_str()));
        if let Some(i) = inst {
            a.set_det_inst(i);
        }
        a.set_det_tab("general".into());
        a.set_det_id(id.clone().into());
        a.set_page(8);
    }
    std::thread::spawn(move || {
        let l = load(&id);
        let _ = app.upgrade_in_event_loop(move |a| {
            if a.get_det_id() == id.as_str() {
                apply(&a, l);
            }
        });
    });
}

pub fn toggle(app: &App, key: &str) {
    let id = app.get_det_id().to_string();
    let on = app.get_det_mods().iter().find(|m| m.key == key).map(|m| m.on).unwrap_or(true);
    let key = key.to_string();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        let game = Paths::new(Paths::default_root()).instance_game_dir(&id);
        let _ = manage::set_enabled(&game, &[key], !on);
        let l = load(&id);
        let _ = weak.upgrade_in_event_loop(move |a| {
            if a.get_det_id() == id.as_str() {
                apply(&a, l);
            }
        });
    });
}

pub fn open_folder(id: &str) {
    let dir = Paths::new(Paths::default_root()).instance_game_dir(id);
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(&dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(&dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(&dir).spawn();
}

pub fn demo(app: &App) {
    let d = |t: &str, s: &str, on: bool| DetailData { title: t.into(), sub: s.into(), on, key: t.into() };
    apply(app, Loaded {
        mods: vec![d("Sodium", "0.6.0 · jellysquid3 · 1.2 MB", true), d("Lithium", "0.14 · jellysquid3 · 640 KB", true), d("Iris Shaders", "1.8 · coderbot · 2.4 MB", false)],
        worlds: vec![d("Yeni Dünya", "84.3 MB · 1 saat önce", true), d("Köy Projesi", "310 MB · 2 gün önce", true)],
        resources: 2,
    });
    if let Some(i) = app.get_instances().iter().next() {
        app.set_det_inst(i);
    }
}

pub fn wire(app: &App, _svc: Option<Services>) {
    let weak = app.as_weak();
    app.on_open_instance(move |id| open(weak.clone(), id.to_string()));
    let weak = app.as_weak();
    app.on_det_toggle(move |k| {
        if let Some(a) = weak.upgrade() {
            toggle(&a, &k);
        }
    });
    let weak = app.as_weak();
    app.on_det_open_folder(move || {
        if let Some(a) = weak.upgrade() {
            open_folder(&a.get_det_id());
        }
    });
}

pub fn shot(app: &App, tab: &str) {
    app.set_det_tab(tab.into());
}

pub fn on_game_exit(_app: &App, _payload: serde_json::Value) {}
pub fn on_game_log(_app: &App, _payload: serde_json::Value) {}
/// `live-relaunch` ve `live-relaunched` olayları
pub fn on_live(_app: &App, _event: &str, _payload: serde_json::Value) {}
