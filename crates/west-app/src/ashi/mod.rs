//! Ashi: köşe maskotu, 3B figür, çökme çözücü, suçlu avı ve rehber balonları (Paket D).
//!
//! - `poses`: ruh halleri + yay-sönümleyici (Ashi3D.tsx portu), `figure`: `skin3d::player` ile çizim
//! - `pet`: köşe maskotu (AshiPet.tsx), `solver`: çökme çözücü, `hunt`: suçlu avı + öneri kartı, `lines`: sözler
//! - Arayüz: `ui/overlays/ashi.slint` (`AshiState`, `SolverState`); iş katmanı: `svc/ashi.rs`

pub mod figure;
pub mod hunt;
pub mod lines;
pub mod pet;
pub mod poses;
pub mod solver;

use crate::render3d::Texture;
use crate::{App, AshiState, Services, SolverState};
use figure::Figure;
use poses::Mood;
use slint::{ComponentHandle, Timer, TimerMode};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Paketli Ashi skini (Mojang'a ulaşılamazsa bu kullanılır)
const BUNDLED_SKIN: &[u8] = include_bytes!("../../ui/assets/ashi-skin.png");

struct Avatar {
    fig: Figure,
    last: Instant,
}

struct Guide {
    steps: Vec<(String, String)>,
    i: usize,
}

thread_local! {
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
    static AVATAR: RefCell<Option<Avatar>> = const { RefCell::new(None) };
    static GUIDE: RefCell<Option<Guide>> = const { RefCell::new(None) };
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

pub fn svc() -> Option<Services> {
    SVC.with(|s| s.borrow().clone())
}

fn decode_skin(png: &[u8]) -> Option<Texture> {
    let img = image::load_from_memory(png).ok()?.to_rgba8();
    Some(Texture::from_image(&crate::skin3d::upgrade_legacy(&img)))
}

/// Skini (paketli ya da Mojang'dan gelen) tüm figürlere uygular
pub fn apply_skin(app: &App, png: &[u8], slim: bool) {
    let Some(tex) = decode_skin(png) else { return };
    AVATAR.with(|a| {
        if let Some(a) = a.borrow_mut().as_mut() {
            a.fig.set_skin(tex.clone(), slim);
        }
    });
    pet::set_skin(app, tex, slim);
}

fn avatar_new() -> Avatar {
    let mut fig = Figure::new((120.0, 150.0), 3.2, 0.9, false);
    fig.facing = -0.3;
    fig.set_mood(Mood::Idle);
    Avatar { fig, last: Instant::now() }
}

/// Küçük figürün (çözücü, av kartı, rehber) ruh hali
pub fn set_avatar_mood(mood: Mood) {
    AVATAR.with(|a| {
        if let Some(a) = a.borrow_mut().as_mut() {
            a.fig.set_mood(mood);
        }
    });
}

fn avatar_active(app: &App) -> bool {
    app.global::<SolverState>().get_open() || app.global::<AshiState>().get_card() != 0 || app.global::<AshiState>().get_guide_open()
}

fn avatar_render(app: &App, step: Option<f32>, jump: Option<f32>) {
    let factor = app.window().scale_factor().clamp(1.0, 2.0);
    let ss = if factor < 1.5 { 2 } else { 1 };
    let img = AVATAR.with(|a| {
        let mut a = a.borrow_mut();
        let a = a.as_mut()?;
        if let Some(t) = jump {
            a.fig.jump_to(t);
        } else if let Some(dt) = step {
            a.fig.advance(dt);
        }
        a.fig.render(factor, ss)
    });
    if let Some(f) = img {
        app.global::<AshiState>().set_avatar(crate::skin3d::frame_image(&f));
    }
}

fn tick(app: &App) {
    // Pencere gizliyken ya da küçültülmüşken çizim yapma (CPU/GPU harcama)
    let w = app.window();
    if !w.is_visible() || w.is_minimized() {
        return;
    }
    pet::tick(app);
    if avatar_active(app) {
        let dt = AVATAR.with(|a| {
            a.borrow_mut().as_mut().map(|a| {
                let now = Instant::now();
                let dt = now.duration_since(a.last).as_secs_f32().min(0.1);
                a.last = now;
                dt
            })
        });
        if let Some(dt) = dt {
            avatar_render(app, Some(dt), None);
        }
    } else {
        AVATAR.with(|a| {
            if let Some(a) = a.borrow_mut().as_mut() {
                a.last = Instant::now();
            }
        });
    }
}

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc.clone());
    AVATAR.with(|a| *a.borrow_mut() = Some(avatar_new()));
    app.global::<AshiState>().set_open(true);
    pet::wire(app);
    solver::wire(app);
    hunt::wire(app);
    wire_guide(app);
    apply_skin(app, BUNDLED_SKIN, true);
    if let Some(s) = &svc {
        s.load_ashi_skin();
    }
    let timer = Timer::default();
    let weak = app.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(33), move || {
        if let Some(a) = weak.upgrade() {
            tick(&a);
        }
    });
    TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

pub fn demo(_app: &App) {}

/// `game-exit`: çöktüyse ve av değilse Ashi Çözücü raporu okur (bulamazsa suçlu avı önerir)
pub fn on_game_exit(_app: &App, payload: serde_json::Value) {
    let id = payload["instanceId"].as_str().unwrap_or_default().to_string();
    let crashed = payload["crashed"].as_bool().unwrap_or(false);
    let during_hunt = payload["duringHunt"].as_bool().unwrap_or(false);
    let mod_count = payload["modCount"].as_u64().unwrap_or(0) as usize;
    if id.is_empty() || !crashed || during_hunt || hunt::running(&id) {
        return;
    }
    if let Some(s) = svc() {
        s.analyze_crash(id, mod_count, true);
    }
}

/// `ashi` olayları (avın ilerlemesi)
pub fn on_event(app: &App, payload: serde_json::Value) {
    hunt::on_event(app, payload);
}

/// Ashi'nin ruh hali ("sit-wave", "happy", …) — köşe maskotu için
pub fn set_mood(app: &App, mood: &str) {
    pet::set_mood(app, mood);
}

/// Bir örneğin son çökmesini çözümlet (elle: günlük sekmesi vb.)
#[allow(dead_code)]
pub fn solve(_app: &App, id: String) {
    if let Some(s) = svc() {
        s.analyze_crash(id, 0, false);
    }
}

// ───────── rehber balonları ─────────

/// Rehber balonu dizisi: (başlık, metin). Ashi sırayla anlatır; "Devam et" / "Geri" / "Anladım, geç".
/// Diğer paketler (WestPhoto, skin düzenleyici) ilk açılışta çağırır.
pub fn guide(app: &App, steps: Vec<(String, String)>) {
    if steps.is_empty() {
        return;
    }
    GUIDE.with(|g| *g.borrow_mut() = Some(Guide { steps, i: 0 }));
    set_avatar_mood(Mood::Wave);
    show_guide(app);
}

fn show_guide(app: &App) {
    let st = app.global::<AshiState>();
    GUIDE.with(|g| match g.borrow().as_ref() {
        Some(g) => {
            let (t, x) = &g.steps[g.i.min(g.steps.len() - 1)];
            st.set_guide_title(t.clone().into());
            st.set_guide_text(x.clone().into());
            st.set_guide_index(g.i as i32);
            st.set_guide_count(g.steps.len() as i32);
            st.set_guide_open(true);
        }
        None => st.set_guide_open(false),
    });
    avatar_render(app, None, Some(0.0));
}

fn wire_guide(app: &App) {
    let weak = app.as_weak();
    app.global::<AshiState>().on_guide_act(move |k| {
        let Some(a) = weak.upgrade() else { return };
        let finished = GUIDE.with(|g| {
            let mut g = g.borrow_mut();
            let Some(gd) = g.as_mut() else { return true };
            match k.as_str() {
                "next" => {
                    if gd.i + 1 < gd.steps.len() {
                        gd.i += 1;
                        false
                    } else {
                        true
                    }
                }
                "back" => {
                    gd.i = gd.i.saturating_sub(1);
                    false
                }
                _ => true,
            }
        });
        if finished {
            GUIDE.with(|g| *g.borrow_mut() = None);
            a.global::<AshiState>().set_guide_open(false);
            set_avatar_mood(Mood::Idle);
        } else {
            set_avatar_mood(Mood::Wave);
            show_guide(&a);
        }
    });
}

// ───────── ekran görüntüsü ─────────

fn shot_size() -> (f32, f32) {
    let a: Vec<String> = std::env::args().collect();
    match a.iter().position(|x| x == "--shot") {
        Some(i) => (a.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(1600.0), a.get(i + 3).and_then(|v| v.parse().ok()).unwrap_or(1000.0)),
        None => (1600.0, 1000.0),
    }
}

/// `WEST_OVERLAY=ashi|ashi-hunt|ashi-done|ashi-offer|ashi-guide|solver|solver-oom|solver-fixed|solver-confirm`
/// `WEST_T` = an (sn), `WEST_MOOD` = ruh hali
pub fn shot(app: &App, overlay: &str) {
    let t = std::env::var("WEST_T").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(3.0);
    let mood = std::env::var("WEST_MOOD").unwrap_or_else(|_| "sit".into());
    match overlay {
        "ashi" => pet::shot(app, &mood, t, &crate::i18n::tr("Buradan manzara güzel."), shot_size()),
        _ => {
            pet::shot(app, "sit", 3.0, "", shot_size());
            if overlay.starts_with("solver") {
                solver::shot(app, overlay);
            } else {
                hunt::shot(app, overlay);
                if overlay == "ashi-guide" {
                    guide(
                        app,
                        vec![
                            ("Katmanlar".into(), "Her değişikliği ayrı bir katmana yap; sonradan kolayca düzeltirsin.".into()),
                            ("Araçlar".into(), "Soldaki araç çubuğundan fırça, silgi ve seçim araçlarına ulaşırsın.".into()),
                            ("Kaydet".into(), "İşin bitince Kaydet'e bas; özgün görüntü yedekte kalır.".into()),
                        ],
                    );
                }
            }
        }
    }
    avatar_render(app, None, Some(t.min(1.0)));
}
