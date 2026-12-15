//! İmleç parçacıkları: fare geçtiği yerde sönen küçük pikseller. Pencere olayları winit'ten dinlenir (Slint fareyi yalnızca
//! öğelerin üstünde bildirir); parçacıklar bir zamanlayıcıyla ilerletilir ve `TrailState.dots` ile çizilir.
//! Zamanlayıcı yalnızca parçacık varken çalışır; kapalıyken hiçbir iş yapılmaz.

use crate::App;
use slint::{ComponentHandle as _, ModelRc, VecModel};
use std::cell::RefCell;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max: f32,
    pub hue: u8,
}

pub const MAX_DOTS: usize = 48;
const STEP: f32 = 1.0 / 30.0;

/// Bir adım ilerletir: konum, ömür; ömrü bitenler atılır
pub fn step(dots: &mut Vec<Dot>, dt: f32) {
    for d in dots.iter_mut() {
        d.x += d.vx * dt;
        d.y += d.vy * dt;
        d.vy += 40.0 * dt;
        d.life -= dt;
    }
    dots.retain(|d| d.life > 0.0);
}

/// Parçacık rengi: vurgu rengi ile pastel tonlar arasında
pub fn tone(hue: u8) -> (u8, u8, u8) {
    match hue % 4 {
        0 => (0xff, 0x8a, 0x4c),
        1 => (0xff, 0xc8, 0x8a),
        2 => (0xb8, 0xa4, 0xff),
        _ => (0xff, 0xf0, 0xe0),
    }
}

struct State {
    on: bool,
    dots: Vec<Dot>,
    last: (f32, f32),
    seed: u32,
    timer: slint::Timer,
    hooked: bool,
}

thread_local! {
    static ST: RefCell<State> = RefCell::new(State { on: false, dots: Vec::new(), last: (-100.0, -100.0), seed: 0x9e37_79b9, timer: slint::Timer::default(), hooked: false });
}

fn rnd(seed: &mut u32) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 17;
    *seed ^= *seed << 5;
    (*seed % 10_000) as f32 / 10_000.0
}

fn push(app: &App) {
    let dots: Vec<crate::TrailDot> = ST.with(|s| {
        s.borrow()
            .dots
            .iter()
            .map(|d| {
                let (r, g, b) = tone(d.hue);
                crate::TrailDot { x: d.x, y: d.y, size: 3.0, c: slint::Color::from_rgb_u8(r, g, b), a: (d.life / d.max).clamp(0.0, 1.0) * 0.85 }
            })
            .collect()
    });
    app.global::<crate::TrailState>().set_dots(ModelRc::new(VecModel::from(dots)));
}

fn cursor_at(app: &App, x: f32, y: f32) {
    let started = ST.with(|s| {
        let mut s = s.borrow_mut();
        if !s.on {
            return false;
        }
        let (dx, dy) = (x - s.last.0, y - s.last.1);
        if dx * dx + dy * dy < 49.0 {
            return false;
        }
        s.last = (x, y);
        for _ in 0..2 {
            let (a, b, c, d) = (rnd(&mut s.seed), rnd(&mut s.seed), rnd(&mut s.seed), rnd(&mut s.seed));
            if s.dots.len() >= MAX_DOTS {
                s.dots.remove(0);
            }
            let max = 0.45 + c * 0.4;
            s.dots.push(Dot { x: x + (a - 0.5) * 8.0, y: y + (b - 0.5) * 8.0, vx: (a - 0.5) * 30.0, vy: (b - 0.5) * 30.0 - 6.0, life: max, max, hue: (d * 4.0) as u8 });
        }
        true
    });
    if started {
        run(app);
    }
}

fn run(app: &App) {
    let weak = app.as_weak();
    ST.with(|s| {
        let s = s.borrow();
        if s.timer.running() {
            return;
        }
        s.timer.start(slint::TimerMode::Repeated, Duration::from_secs_f32(STEP), move || {
            let Some(a) = weak.upgrade() else { return };
            let empty = ST.with(|s| {
                let mut s = s.borrow_mut();
                step(&mut s.dots, STEP);
                s.dots.is_empty()
            });
            push(&a);
            if empty {
                ST.with(|s| s.borrow().timer.stop());
            }
        });
    });
}

/// Ayar değişince açar/kapatır; pencere olayı kancası ilk açılışta bir kez bağlanır
pub fn set_enabled(app: &App, on: bool) {
    let hook = ST.with(|s| {
        let mut s = s.borrow_mut();
        s.on = on;
        if !on {
            s.dots.clear();
        }
        on && !std::mem::replace(&mut s.hooked, true)
    });
    if !on {
        push(app);
    }
    if hook {
        use slint::winit_030::{winit, EventResult, WinitWindowAccessor};
        let weak = app.as_weak();
        app.window().on_winit_window_event(move |w, ev| {
            if let (winit::event::WindowEvent::CursorMoved { position, .. }, Some(a)) = (ev, weak.upgrade()) {
                let k = w.scale_factor();
                cursor_at(&a, position.x as f32 / k, position.y as f32 / k);
            }
            EventResult::Propagate
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dots_fade_and_expire() {
        let mut d = vec![Dot { x: 0.0, y: 0.0, vx: 30.0, vy: 0.0, life: 0.1, max: 0.5, hue: 0 }, Dot { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, life: 1.0, max: 1.0, hue: 1 }];
        step(&mut d, 0.05);
        assert_eq!(d.len(), 2);
        assert!((d[0].x - 1.5).abs() < 1e-4);
        step(&mut d, 0.06);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].hue, 1);
    }

    #[test]
    fn tones_cycle() {
        assert_eq!(tone(0), tone(4));
        assert_ne!(tone(0), tone(1));
    }
}
