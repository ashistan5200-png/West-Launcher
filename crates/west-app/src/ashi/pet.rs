//! Köşe maskotu (`AshiPet.tsx` portu): sol altta, "Ayarlar"ın üstündeki çizgide oturur. Fareyle tutulup kenarlara
//! bırakılabilir; boştayken etrafa bakar, altın elma yer, el sallar; 30 sn girdi olmazsa uyur.
//!
//! Slint'te genel işaretçi takibi yoktur (tüm pencereyi kaplayan bir TouchArea tıklamaları çalardı): kafa imleci
//! yalnızca Ashi'nin kendi TouchArea'sı üstündeyken izler, aksi halde pencere merkezine göz atar.

use super::figure::Figure;
use super::lines;
use super::poses::Mood;
use crate::i18n::tr;
use crate::{App, AshiState, HintEdge};
use serde::{Deserialize, Serialize};
use slint::{ComponentHandle, ModelRc, VecModel};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Tuvalin mantıksal boyutu ve ölçeği (1 oyuncu pikseli = 4 mantıksal piksel)
pub const CANVAS: (f32, f32) = (200.0, 230.0);
pub const UNIT: f32 = 4.0;
pub const PERCH_FRAC: f32 = 0.76;
const SLEEP_AFTER: Duration = Duration::from_secs(30);
const SIDEBAR_L: f32 = 14.0;
const SIDEBAR_W: f32 = 236.0;
/// Figürün oturma çizgisinin üstündeki boyu (baş üstü), balon için
const HEAD_ABOVE: f32 = 128.0;
/// Sürüklenirken pencere sınırlarından figür yarı boyutları
const HALF_W: f32 = 52.0;
const ABOVE: f32 = 108.0;
const BELOW: f32 = 21.0;
const FAR: Duration = Duration::from_secs(1_000_000);

/// Ashi'nin oturabileceği kenarlar (pencere koordinatları sabit sabitlerden çıkar)
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Spot {
    /// Kenar çubuğundaki `idx`'inci öğenin üst kenarı (7 = Ayarlar), `fx` kenar boyunca konum
    Nav { idx: i32, fx: f32 },
    /// Pencerenin alt kenarı
    Floor { fx: f32 },
    /// Ana sayfadaki `idx`'inci kartın (`home::IDS` sırası) üst kenarı; kart görünmüyorsa Ashi eski yerinde oturur
    Card { idx: u8, fx: f32 },
}

thread_local! {
    /// Ana sayfadaki kartların pencere koordinatlarındaki üst kenarı: (x, y, genişlik); `home::IDS` sırasıyla, görünmeyen None
    static CARDS: RefCell<Vec<Option<(f32, f32, f32)>>> = const { RefCell::new(Vec::new()) };
}

fn card_rect(idx: u8) -> Option<(f32, f32, f32)> {
    CARDS.with(|c| c.borrow().get(idx as usize).copied().flatten())
}

/// Kart kenarlarında yakalama için yatay payı (kenar boyunca oturma aralığı)
pub fn card_edge(x: f32, w: f32) -> (f32, f32) {
    (x + 0.08 * w, x + 0.92 * w)
}

pub const HOME: Spot = Spot::Nav { idx: 7, fx: 0.74 };

pub fn nav_y(idx: i32, win_h: f32) -> f32 {
    if idx >= 7 {
        win_h - 88.0
    } else {
        80.0 + idx as f32 * 44.0
    }
}

pub fn spot_xy(s: &Spot, win: (f32, f32)) -> (f32, f32) {
    match s {
        Spot::Nav { idx, fx } => (SIDEBAR_L + fx.clamp(0.08, 0.92) * SIDEBAR_W, nav_y(*idx, win.1)),
        Spot::Floor { fx } => (fx.clamp(0.05, 0.95) * win.0.max(1.0), win.1 - 4.0),
        Spot::Card { idx, fx } => match card_rect(*idx) {
            Some((x, y, w)) => (x + fx.clamp(0.08, 0.92) * w, y),
            None => spot_xy(&HOME, win),
        },
    }
}

/// İmlece en yakın kenar: (kenar, konum, uzaklık)
pub fn nearest(px: f32, py: f32, win: (f32, f32), max: f32) -> Option<(Spot, (f32, f32), f32)> {
    let mut best: Option<(Spot, (f32, f32), f32)> = None;
    let lo = SIDEBAR_L + 0.08 * SIDEBAR_W;
    let hi = SIDEBAR_L + 0.92 * SIDEBAR_W;
    for idx in 0..=7 {
        let y = nav_y(idx, win.1);
        let x = px.clamp(lo, hi);
        let d = (px - x).hypot(py - y);
        if d <= max && best.map(|b| d < b.2).unwrap_or(true) {
            let fx = (x - SIDEBAR_L) / SIDEBAR_W;
            best = Some((Spot::Nav { idx, fx }, (x, y), d));
        }
    }
    for (idx, c) in CARDS.with(|c| c.borrow().clone()).into_iter().enumerate() {
        let Some((cx, cy, cw)) = c else { continue };
        let (lo, hi) = card_edge(cx, cw);
        let x = px.clamp(lo, hi);
        let d = (px - x).hypot(py - cy);
        if d <= max && best.map(|b| d < b.2).unwrap_or(true) {
            best = Some((Spot::Card { idx: idx as u8, fx: (x - cx) / cw }, (x, cy), d));
        }
    }
    let y = win.1 - 4.0;
    let d = (py - y).abs();
    if d <= max && best.map(|b| d < b.2).unwrap_or(true) {
        let fx = (px / win.0.max(1.0)).clamp(0.05, 0.95);
        best = Some((Spot::Floor { fx }, (fx * win.0, y), d));
    }
    best
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Mode {
    Perched,
    Drag,
    Fly,
    Throw,
}

#[derive(Clone, Copy, Debug)]
enum Act {
    /// `from` ruh halindeyse `to`'ya geç
    MoodIf(Mood, Mood),
    ClearBubble(u32),
    /// Uzun süre tutuldu: debelen
    Struggle,
    StruggleAgain,
    /// Altın elma bitti
    AteApple,
    /// Uyanınca irkilme bitti
    Startled,
    /// Çarpma bitti
    OuchDone,
}

struct Fly {
    sx: f32,
    sy: f32,
    t0: Instant,
    d: f32,
    arc: f32,
}

struct Drag {
    gx: f32,
    gy: f32,
    sx: f32,
    sy: f32,
    moved: bool,
    cand: Option<Spot>,
}

#[derive(Default)]
struct Phys {
    tilt_v: f32,
    rvx: f32,
    rvy: f32,
    px: f32,
    py: f32,
    vx: f32,
    vy: f32,
    t0: Option<Instant>,
    last_hit: Option<Instant>,
    recoil: (f32, f32),
}

pub struct Rng(u64);
impl Rng {
    pub fn new() -> Rng {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(88172645463325252);
        Rng(n | 1)
    }
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }
    pub fn pick(&mut self) -> usize {
        (self.next() >> 33) as usize
    }
}

pub struct Pet {
    pub fig: Figure,
    mode: Mode,
    pub win: (f32, f32),
    pos: (f32, f32),
    perch: Option<Spot>,
    fly: Option<Fly>,
    drag: Option<Drag>,
    pointer: (f32, f32),
    hover: bool,
    last_input: Instant,
    busy_until: Instant,
    asleep: bool,
    bubble: Option<(String, Instant, u32)>,
    bubble_id: u32,
    tasks: Vec<(Instant, Act)>,
    next_event: Instant,
    phys: Phys,
    last_tick: Instant,
    last_hover_wave: Option<Instant>,
    last_click: Option<Instant>,
    struggling: bool,
    pub enabled: bool,
    pub sfx: bool,
    rng: Rng,
    perch_px: (f32, f32),
}

thread_local! {
    static PET: RefCell<Option<Pet>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut Pet) -> R) -> Option<R> {
    PET.with(|p| p.borrow_mut().as_mut().map(f))
}

impl Pet {
    pub fn new() -> Pet {
        let mut fig = Figure::new(CANVAS, UNIT, PERCH_FRAC, true);
        fig.set_mood(Mood::Sit);
        let pp = fig.perch_px();
        let now = Instant::now();
        let mut rng = Rng::new();
        let next = now + Duration::from_millis(9_000 + (rng.f() * 12_000.0) as u64);
        Pet {
            fig,
            mode: Mode::Perched,
            win: (1280.0, 800.0),
            pos: (0.0, 0.0),
            perch: crate::prefs::get::<Spot>("ashi.perch"),
            fly: None,
            drag: None,
            pointer: (-999.0, -999.0),
            hover: false,
            last_input: now,
            busy_until: now,
            asleep: false,
            bubble: None,
            bubble_id: 0,
            tasks: vec![],
            next_event: next,
            phys: Phys::default(),
            last_tick: now,
            last_hover_wave: None,
            last_click: None,
            struggling: false,
            enabled: crate::prefs::get::<bool>("ashi.enabled").unwrap_or(true),
            sfx: crate::prefs::get::<bool>("ashi.sfx").unwrap_or(true),
            rng,
            perch_px: (pp.x, pp.y),
        }
    }

    fn spot(&self) -> (f32, f32) {
        spot_xy(&self.perch.unwrap_or(HOME), self.win)
    }

    fn later(&mut self, ms: u64, a: Act) {
        self.tasks.push((Instant::now() + Duration::from_millis(ms), a));
    }

    fn say(&mut self, text: String, ms: u64) {
        self.bubble_id += 1;
        let id = self.bubble_id;
        self.bubble = Some((text, Instant::now() + Duration::from_millis(ms), id));
        self.later(ms, Act::ClearBubble(id));
    }

    fn set(&mut self, m: Mood) {
        self.fig.set_mood(m);
    }

    fn bounds(&self) -> (f32, f32, f32, f32) {
        (HALF_W + 2.0, self.win.0 - HALF_W - 2.0, 40.0 + ABOVE, self.win.1 - BELOW - 2.0)
    }

    fn bump(&mut self) {
        if !self.asleep {
            self.last_input = Instant::now();
        }
    }

    fn drag_mood(&self) -> Mood {
        if self.struggling {
            Mood::Struggle
        } else {
            Mood::Held
        }
    }

    fn ouch(&mut self, speed: f32, nx: f32, ny: f32) {
        let now = Instant::now();
        if self.phys.last_hit.map(|t| now.duration_since(t) < Duration::from_millis(900)).unwrap_or(false) || speed < 230.0 {
            return;
        }
        self.phys.last_hit = Some(now);
        let k = (speed / 60.0).min(14.0);
        self.phys.recoil = (nx * k, ny * k);
        self.set(Mood::Ouch);
        let l = lines::ouch_line(self.rng.pick());
        self.say(l, 1300);
        self.later(1100, Act::OuchDone);
    }

    fn fly_to(&mut self) {
        let cur = self.pos;
        let tg = self.spot();
        let dist = (tg.0 - cur.0).hypot(tg.1 - cur.1);
        self.fly = Some(Fly { sx: cur.0, sy: cur.1, t0: Instant::now(), d: (0.42 + dist / 1500.0).min(0.95), arc: (dist * 0.28).clamp(36.0, 150.0) });
        self.mode = Mode::Fly;
        self.asleep = false;
        self.clear_hold();
        self.set(Mood::Jump);
    }

    fn clear_hold(&mut self) {
        self.tasks.retain(|(_, a)| !matches!(a, Act::Struggle | Act::StruggleAgain));
        self.struggling = false;
    }

    fn startle(&mut self) {
        self.asleep = false;
        self.last_input = Instant::now();
        self.busy_until = Instant::now() + Duration::from_millis(2200);
        self.set(Mood::Scare);
        self.say(tr("Aaah!"), 1100);
        self.later(1400, Act::Startled);
    }

    fn run_task(&mut self, a: Act) {
        match a {
            Act::MoodIf(from, to) => {
                if self.fig.mood == from {
                    self.set(to);
                }
            }
            Act::ClearBubble(id) => {
                if self.bubble.as_ref().map(|b| b.2 == id).unwrap_or(false) {
                    self.bubble = None;
                }
            }
            Act::Struggle => {
                if self.mode != Mode::Drag {
                    return;
                }
                self.struggling = true;
                if self.fig.mood == Mood::Held {
                    self.set(Mood::Struggle);
                }
                self.say(lines::hold_line(0), 1800);
                self.later(2600, Act::StruggleAgain);
            }
            Act::StruggleAgain => {
                if self.mode != Mode::Drag {
                    return;
                }
                let l = lines::hold_line(self.rng.pick());
                self.say(l, 1600);
                self.later(2600, Act::StruggleAgain);
            }
            Act::AteApple => {
                if self.fig.mood == Mood::Eat {
                    self.set(Mood::SitWave);
                    self.say(tr("Altın elma bitti!"), 1800);
                    self.later(1500, Act::MoodIf(Mood::SitWave, Mood::Sit));
                }
            }
            Act::Startled => {
                if self.fig.mood == Mood::Scare {
                    self.set(Mood::Sit);
                    self.say(tr("Ödümü patlattın!"), 2200);
                }
            }
            Act::OuchDone => {
                if self.fig.mood == Mood::Ouch {
                    let m = if self.mode == Mode::Drag { self.drag_mood() } else { Mood::Held };
                    self.set(m);
                }
            }
        }
    }

    /// Boştayken rastgele olaylar ve uyku
    fn idle_events(&mut self, now: Instant) {
        if self.mode != Mode::Perched || now < self.busy_until || self.fig.mood != Mood::Sit {
            return;
        }
        if now.duration_since(self.last_input) > SLEEP_AFTER {
            self.asleep = true;
            self.set(Mood::Sleep);
            return;
        }
        if now < self.next_event {
            return;
        }
        self.next_event = now + Duration::from_millis(9_000 + (self.rng.f() * 12_000.0) as u64);
        let r = self.rng.f();
        if r < 0.4 {
            self.busy_until = now + Duration::from_millis(4200);
            self.set(Mood::Eat);
            self.later(3700, Act::AteApple);
        } else if r < 0.75 {
            self.busy_until = now + Duration::from_millis(2600);
            self.set(Mood::SitWave);
            self.later(2400, Act::MoodIf(Mood::SitWave, Mood::Sit));
        } else {
            let l = lines::pet_line(self.rng.pick());
            self.say(l, 2600);
        }
    }

    /// Bir adım: konum, fizik, poz
    fn step(&mut self, dt: f32) {
        let now = Instant::now();
        // zamanlanmış işler
        let mut due = vec![];
        self.tasks.retain(|(at, a)| {
            if *at <= now {
                due.push(*a);
                false
            } else {
                true
            }
        });
        for a in due {
            self.run_task(a);
        }
        if let Some((_, until, _)) = &self.bubble {
            if *until + Duration::from_millis(50) < now {
                self.bubble = None;
            }
        }
        self.idle_events(now);

        let tg = self.spot();
        match self.mode {
            Mode::Perched => self.pos = tg,
            Mode::Fly => {
                if let Some(f) = &self.fly {
                    let u = (now.duration_since(f.t0).as_secs_f32() / f.d).min(1.0);
                    let e = u * u * (3.0 - 2.0 * u);
                    self.pos = (f.sx + (tg.0 - f.sx) * e, f.sy + (tg.1 - f.sy) * e - f.arc * 4.0 * u * (1.0 - u));
                    if u >= 1.0 {
                        self.mode = Mode::Perched;
                        self.fly = None;
                        self.pos = tg;
                        self.set(Mood::Land);
                        self.later(260, Act::MoodIf(Mood::Land, Mood::Sit));
                    }
                }
            }
            Mode::Drag => {
                if let Some(d) = &self.drag {
                    let (min_x, max_x, min_y, max_y) = self.bounds();
                    let rx = self.pointer.0 - d.gx;
                    let ry = self.pointer.1 - d.gy;
                    let dtp = dt.clamp(0.001, 0.05);
                    self.phys.rvx += ((rx - self.phys.px) / dtp - self.phys.rvx) * 0.3;
                    self.phys.rvy += ((ry - self.phys.py) / dtp - self.phys.rvy) * 0.3;
                    self.phys.px = rx;
                    self.phys.py = ry;
                    let (cx, cy) = (rx.clamp(min_x, max_x), ry.clamp(min_y, max_y));
                    let (rvx, rvy) = (self.phys.rvx.abs(), self.phys.rvy.abs());
                    if rx < min_x {
                        self.ouch(rvx, 1.0, 0.0);
                    } else if rx > max_x {
                        self.ouch(rvx, -1.0, 0.0);
                    }
                    if ry < min_y {
                        self.ouch(rvy, 0.0, 1.0);
                    } else if ry > max_y {
                        self.ouch(rvy, 0.0, -1.0);
                    }
                    self.pos = (cx + self.phys.recoil.0, cy + self.phys.recoil.1);
                }
            }
            Mode::Throw => {
                let (min_x, max_x, min_y, max_y) = self.bounds();
                let dtp = dt.clamp(0.001, 0.033);
                self.phys.vy += 2300.0 * dtp;
                self.pos.0 += self.phys.vx * dtp;
                self.pos.1 += self.phys.vy * dtp;
                if self.pos.0 < min_x {
                    self.pos.0 = min_x;
                    let v = self.phys.vx.abs();
                    self.ouch(v, 1.0, 0.0);
                    self.phys.vx = v * 0.5;
                } else if self.pos.0 > max_x {
                    self.pos.0 = max_x;
                    let v = self.phys.vx.abs();
                    self.ouch(v, -1.0, 0.0);
                    self.phys.vx = -v * 0.5;
                }
                if self.pos.1 < min_y {
                    self.pos.1 = min_y;
                    let v = self.phys.vy.abs();
                    self.ouch(v, 0.0, 1.0);
                    self.phys.vy = v * 0.5;
                }
                let mut rest = false;
                if self.pos.1 > max_y {
                    self.pos.1 = max_y;
                    if self.phys.vy > 380.0 {
                        let v = self.phys.vy;
                        self.ouch(v, 0.0, -1.0);
                    }
                    self.phys.vy *= -0.4;
                    self.phys.vx *= 0.8;
                    rest = self.phys.vy.abs() < 160.0;
                }
                if rest || self.phys.t0.map(|t| now.duration_since(t) > Duration::from_millis(1800)).unwrap_or(true) {
                    let c = nearest(self.pos.0, self.pos.1, self.win, 99999.0);
                    self.set_perch(c.map(|c| c.0));
                    self.fly_to();
                }
            }
        }
        // geri tepme sönümü, sarkaç eğimi
        let dtp = dt.clamp(0.001, 0.05);
        let k = (-dtp * 11.0).exp();
        self.phys.recoil = (self.phys.recoil.0 * k, self.phys.recoil.1 * k);
        let swinging = matches!(self.mode, Mode::Drag | Mode::Throw);
        let vxs = if self.mode == Mode::Throw { self.phys.vx } else { self.phys.rvx };
        let target = if swinging { (-vxs * 0.0012).clamp(-0.6, 0.6) } else { 0.0 };
        self.phys.tilt_v += (80.0 * (target - self.fig.tilt) - 7.0 * self.phys.tilt_v) * dtp;
        self.fig.tilt += self.phys.tilt_v * dtp;
        if !swinging && self.fig.tilt.abs() < 0.002 && self.phys.tilt_v.abs() < 0.01 {
            self.fig.tilt = 0.0;
        }
        // bakış: yalnızca üstündeyken imleci izler, aksi halde pencere merkezine göz atar
        self.fig.look = if self.hover {
            (((self.pointer.0 - self.pos.0) / 160.0).clamp(-1.0, 1.0), ((self.pointer.1 - (self.pos.1 - 90.0)) / 130.0).clamp(-1.0, 1.0))
        } else {
            (((self.win.0 * 0.5 - self.pos.0) / 600.0).clamp(-0.5, 0.5), 0.0)
        };
        self.fig.advance(dt);
    }

    fn set_perch(&mut self, p: Option<Spot>) {
        self.perch = p;
        #[cfg(test)]
        return;
        #[allow(unreachable_code)]
        match p {
            Some(s) => crate::prefs::set("ashi.perch", &s),
            None => crate::prefs::set("ashi.perch", &Option::<Spot>::None),
        }
    }

    fn hints(&self) -> Vec<HintEdge> {
        let Some(d) = &self.drag else { return vec![] };
        if !d.moved {
            return vec![];
        }
        let (px, py) = self.pointer;
        let mut out: Vec<(f32, HintEdge)> = vec![];
        for idx in 0..=7 {
            let y = nav_y(idx, self.win.1);
            let dist = (py - y).abs().hypot(if px < SIDEBAR_L { SIDEBAR_L - px } else if px > SIDEBAR_L + SIDEBAR_W { px - SIDEBAR_L - SIDEBAR_W } else { 0.0 });
            if dist < 240.0 {
                out.push((dist, HintEdge { x: SIDEBAR_L + 16.0, y, w: SIDEBAR_W - 32.0, best: false }));
            }
        }
        let fy = self.win.1 - 3.0;
        if (py - fy).abs() < 240.0 {
            out.push(((py - fy).abs(), HintEdge { x: (px - 100.0).max(0.0), y: fy, w: 200.0, best: false }));
        }
        out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let mut v: Vec<HintEdge> = out.into_iter().take(4).map(|x| x.1).collect();
        if let Some(c) = d.cand {
            let (x, y) = spot_xy(&c, self.win);
            v.push(HintEdge { x: x - 40.0, y, w: 80.0, best: true });
        }
        v
    }

    /// İşaretçi olayı: kind 0 bas, 1 hareket, 2 bırak, 3 girdi, 4 çıktı
    fn pointer(&mut self, x: f32, y: f32, kind: i32) {
        match kind {
            0 => {
                self.pointer = (x, y);
                self.bump();
                if self.mode == Mode::Fly {
                    return;
                }
                self.drag = Some(Drag { gx: x - self.pos.0, gy: y - self.pos.1, sx: x, sy: y, moved: false, cand: None });
            }
            1 => {
                self.pointer = (x, y);
                self.hover = true;
                let win = self.win;
                let mut start = false;
                if let Some(d) = self.drag.as_mut() {
                    if !d.moved && (x - d.sx).hypot(y - d.sy) > 5.0 {
                        d.moved = true;
                        start = true;
                    }
                    if d.moved {
                        d.cand = nearest(x, y + 8.0, win, 80.0).map(|c| c.0);
                    }
                }
                if start {
                    self.mode = Mode::Drag;
                    self.asleep = false;
                    self.busy_until = Instant::now() + FAR;
                    self.set(Mood::Held);
                    self.bubble = None;
                    let g = self.drag.as_ref().map(|d| (d.gx, d.gy)).unwrap_or((0.0, 0.0));
                    self.phys.rvx = 0.0;
                    self.phys.rvy = 0.0;
                    self.phys.px = x - g.0;
                    self.phys.py = y - g.1;
                    self.clear_hold();
                    self.later(3500, Act::Struggle);
                }
            }
            2 => {
                let Some(d) = self.drag.take() else { return };
                if !d.moved {
                    self.click();
                    return;
                }
                self.clear_hold();
                let speed = self.phys.rvx.hypot(self.phys.rvy);
                if speed > 750.0 {
                    self.phys.vx = self.phys.rvx.clamp(-2200.0, 2200.0);
                    self.phys.vy = self.phys.rvy.clamp(-2200.0, 2200.0);
                    self.phys.t0 = Some(Instant::now());
                    self.mode = Mode::Throw;
                    self.busy_until = Instant::now() + FAR;
                    self.set(Mood::Held);
                    return;
                }
                self.busy_until = Instant::now() + Duration::from_millis(700);
                self.set_perch(d.cand);
                self.fly_to();
            }
            3 => {
                self.hover = true;
                let now = Instant::now();
                if self.mode != Mode::Perched
                    || self.asleep
                    || self.fig.mood != Mood::Sit
                    || now < self.busy_until
                    || self.last_hover_wave.map(|t| now.duration_since(t) < Duration::from_secs(9)).unwrap_or(false)
                {
                    return;
                }
                self.last_hover_wave = Some(now);
                self.busy_until = now + Duration::from_millis(1800);
                self.set(Mood::SitWave);
                self.later(1700, Act::MoodIf(Mood::SitWave, Mood::Sit));
            }
            _ => self.hover = false,
        }
    }

    fn click(&mut self) {
        let now = Instant::now();
        if self.mode != Mode::Perched {
            return;
        }
        if self.asleep {
            self.startle();
            return;
        }
        self.busy_until = now + Duration::from_millis(1800);
        let dbl = self.last_click.map(|t| now.duration_since(t) < Duration::from_millis(380)).unwrap_or(false);
        self.last_click = Some(now);
        self.set(Mood::SitWave);
        if dbl {
            self.say(tr("Yaşasın!"), 1500);
            self.later(1800, Act::MoodIf(Mood::SitWave, Mood::Sit));
        } else {
            let l = lines::pet_line(self.rng.pick());
            self.say(l, 2400);
            self.later(1600, Act::MoodIf(Mood::SitWave, Mood::Sit));
        }
    }
}

// ───────── arayüze yansıtma ─────────

fn push_layout(app: &App, p: &Pet) {
    let st = app.global::<AshiState>();
    st.set_pet_left(p.pos.0 - p.perch_px.0);
    st.set_pet_top(p.pos.1 - p.perch_px.1);
    st.set_bubble_x(p.pos.0);
    st.set_bubble_y(p.pos.1 - HEAD_ABOVE);
}

fn push(app: &App, p: &Pet, render: bool) {
    let st = app.global::<AshiState>();
    push_layout(app, p);
    st.set_pet_visible(p.enabled && p.fig.has_skin());
    st.set_sleeping(p.fig.mood == Mood::Sleep);
    st.set_dragging(p.mode == Mode::Drag);
    st.set_bubble(p.bubble.as_ref().map(|b| b.0.clone()).unwrap_or_default().into());
    let hints = p.hints();
    st.set_hints(ModelRc::new(VecModel::from(hints)));
    if render && p.enabled {
        let factor = app.window().scale_factor().clamp(1.0, 2.0);
        let ss = if factor < 1.5 { 2 } else { 1 };
        if let Some(f) = p.fig.render(factor, ss) {
            st.set_pet_frame(crate::skin3d::frame_image(&f));
        }
    }
}

/// Pencere yeniden boyutlanınca konumu hemen güncelle
pub fn resized(app: &App, w: f32, h: f32) {
    with(|p| {
        if w > 100.0 && h > 100.0 {
            p.win = (w, h);
        }
        if p.mode == Mode::Perched {
            p.pos = p.spot();
        }
        push_layout(app, p);
    });
}

pub fn bump() {
    with(|p| p.bump());
}

pub fn set_skin(app: &App, tex: crate::render3d::Texture, slim: bool) {
    with(|p| {
        p.fig.set_skin(tex, slim);
        push(app, p, true);
    });
}

/// Ana sayfa açıkken kartların pencere koordinatlarını okur (kaydırmayla birlikte değişir)
fn update_cards(app: &App) {
    use slint::Model;
    let hs = app.global::<crate::HomeState>();
    let cards: Vec<Option<(f32, f32, f32)>> = if app.get_page() == 0 && !hs.get_editing() {
        let (ax, ay) = (hs.get_grid_ax(), hs.get_grid_ay());
        let win_h = app.window().size().height as f32 / app.window().scale_factor();
        let mut v: Vec<Option<(f32, f32, f32)>> = vec![None; crate::home::IDS.len()];
        for s in hs.get_slots().iter() {
            if let Some(i) = crate::home::IDS.iter().position(|id| *id == s.id.as_str()) {
                let y = ay + s.y;
                if y > 60.0 && y < win_h - 40.0 {
                    v[i] = Some((ax + s.x, y, s.w));
                }
            }
        }
        v
    } else {
        Vec::new()
    };
    CARDS.with(|c| {
        if *c.borrow() != cards {
            *c.borrow_mut() = cards;
        }
    });
}

pub fn tick(app: &App) {
    let dt = with(|p| {
        let now = Instant::now();
        let dt = now.duration_since(p.last_tick).as_secs_f32().min(0.1);
        p.last_tick = now;
        dt
    })
    .unwrap_or(0.033);
    update_cards(app);
    // ayarlar sayfasındaki anahtarlar
    let st = app.global::<AshiState>();
    let (want_on, want_sfx) = (st.get_pet_enabled(), st.get_sfx());
    // oyun açıkken Ashi yerinde durur (CPU harcama)
    let resting = !crate::host::running_ids().is_empty();
    with(|p| {
        if p.enabled != want_on {
            p.enabled = want_on;
            crate::prefs::set("ashi.enabled", &want_on);
        }
        if p.sfx != want_sfx {
            p.sfx = want_sfx;
            crate::prefs::set("ashi.sfx", &want_sfx);
        }
        if !p.enabled || resting {
            push(app, p, false);
            return;
        }
        p.step(dt);
        push(app, p, true);
    });
}

pub fn wire(app: &App) {
    PET.with(|p| *p.borrow_mut() = Some(Pet::new()));
    let st = app.global::<AshiState>();
    with(|p| {
        st.set_pet_enabled(p.enabled);
        st.set_sfx(p.sfx);
        p.pos = p.spot();
    });
    st.on_pointer(|x, y, k| {
        with(|p| p.pointer(x, y, k));
    });
    st.on_bump(bump);
    let weak = app.as_weak();
    st.on_resized(move |w, h| {
        if let Some(a) = weak.upgrade() {
            resized(&a, w, h);
        }
    });
}

/// Ashi'nin ruh halini dışarıdan ayarla (ör. kurulum sihirbazı)
pub fn set_mood(app: &App, mood: &str) {
    with(|p| {
        p.fig.set_mood(Mood::from_key(mood));
        p.busy_until = Instant::now() + Duration::from_millis(2500);
        push(app, p, false);
    });
}

/// Ekran görüntüsü: belirli bir an, ruh hali ve balon
pub fn shot(app: &App, mood: &str, t: f32, bubble: &str, win: (f32, f32)) {
    with(|p| {
        p.win = win;
        p.pos = p.spot();
        p.fig.set_mood(Mood::from_key(mood));
        p.fig.jump_to(t);
        if !bubble.is_empty() {
            p.bubble = Some((bubble.to_string(), Instant::now() + Duration::from_secs(3600), 0));
        }
        p.enabled = true;
        push(app, p, true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_spot_is_above_settings() {
        let (x, y) = spot_xy(&HOME, (1600.0, 1000.0));
        assert!((y - 912.0).abs() < 0.5, "{y}");
        assert!(x > 150.0 && x < 250.0, "{x}");
        // MainState.sidebar-y-of(0) = nav-top = 80
        assert_eq!(nav_y(0, 1000.0), 80.0);
        assert_eq!(nav_y(3, 1000.0), 212.0);
    }

    #[test]
    fn card_tops_are_perches_while_visible() {
        let win = (1600.0, 1000.0);
        CARDS.with(|c| *c.borrow_mut() = vec![None, Some((300.0, 500.0, 400.0))]);
        let (s, xy, _) = nearest(500.0, 495.0, win, 80.0).unwrap();
        assert!(matches!(s, Spot::Card { idx: 1, .. }), "{s:?}");
        assert_eq!(xy.1, 500.0);
        assert_eq!(spot_xy(&Spot::Card { idx: 1, fx: 0.5 }, win), (500.0, 500.0));
        // kart gizlenince Ashi eski yerine döner
        CARDS.with(|c| c.borrow_mut().clear());
        assert_eq!(spot_xy(&Spot::Card { idx: 1, fx: 0.5 }, win), spot_xy(&HOME, win));
    }

    #[test]
    fn nearest_prefers_closest_edge_and_respects_max() {
        let win = (1600.0, 1000.0);
        let (s, _, d) = nearest(120.0, 215.0, win, 80.0).unwrap();
        assert_eq!(s, Spot::Nav { idx: 3, fx: ((120.0 - SIDEBAR_L) / SIDEBAR_W) });
        assert!(d < 5.0);
        assert!(nearest(800.0, 500.0, win, 80.0).is_none());
        let (s, _, _) = nearest(800.0, 990.0, win, 80.0).unwrap();
        assert!(matches!(s, Spot::Floor { .. }));
        assert!(nearest(800.0, 500.0, win, 99999.0).is_some());
    }

    /// Sürükle-bırak: ana kenardan 4. kenara bırakınca zıplayıp oraya oturur, sonra otururken uyumaz
    #[test]
    fn drag_and_drop_lands_on_the_new_perch() {
        let mut p = Pet::new();
        p.win = (1600.0, 1000.0);
        p.perch = None;
        p.enabled = true;
        p.step(0.033);
        let home = p.pos;
        assert!((home.1 - 912.0).abs() < 0.5);
        // tut, uzağa sürükle, 4. öğenin (Skinler) üst kenarına bırak
        p.pointer(home.0, home.1 - 40.0, 0);
        p.pointer(home.0 + 8.0, home.1 - 60.0, 1);
        assert_eq!(p.mode, Mode::Drag);
        assert_eq!(p.fig.mood, Mood::Held);
        let (tx, ty) = (150.0, 256.0 - 8.0);
        for i in 1..=10 {
            let f = i as f32 / 10.0;
            p.pointer(home.0 + (tx - home.0) * f, (home.1 - 60.0) + (ty - (home.1 - 60.0)) * f, 1);
            p.step(0.033);
            std::thread::sleep(Duration::from_millis(40));
        }
        // yavaş bırakış (hızlı olsaydı fırlatılırdı)
        p.phys.rvx = 0.0;
        p.phys.rvy = 0.0;
        p.pointer(tx, ty, 2);
        assert_eq!(p.mode, Mode::Fly);
        assert!(matches!(p.perch, Some(Spot::Nav { idx: 4, .. })), "{:?}", p.perch);
        for _ in 0..80 {
            p.step(0.02);
            std::thread::sleep(Duration::from_millis(20));
            if p.mode == Mode::Perched {
                break;
            }
        }
        assert_eq!(p.mode, Mode::Perched);
        let want = spot_xy(&p.perch.unwrap(), p.win);
        assert_eq!(p.pos, want);
        assert!(matches!(p.fig.mood, Mood::Land | Mood::Sit));
    }

    #[test]
    fn click_waves_and_long_inactivity_sleeps_then_click_startles() {
        let mut p = Pet::new();
        p.win = (1600.0, 1000.0);
        p.perch = None;
        p.step(0.033);
        p.pointer(p.pos.0, p.pos.1 - 40.0, 0);
        p.pointer(p.pos.0, p.pos.1 - 40.0, 2);
        assert_eq!(p.fig.mood, Mood::SitWave);
        assert!(p.bubble.is_some());
        p.fig.set_mood(Mood::Sit);
        p.busy_until = Instant::now();
        p.last_input = Instant::now() - Duration::from_secs(31);
        p.next_event = Instant::now() + Duration::from_secs(100);
        p.step(0.033);
        assert_eq!(p.fig.mood, Mood::Sleep);
        assert!(p.asleep);
        p.pointer(p.pos.0, p.pos.1 - 40.0, 0);
        p.pointer(p.pos.0, p.pos.1 - 40.0, 2);
        assert_eq!(p.fig.mood, Mood::Scare);
        assert!(!p.asleep);
    }

    #[test]
    fn spot_serializes_roundtrip() {
        let s = Spot::Floor { fx: 0.4 };
        let j = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<Spot>(&j).unwrap(), s);
        let n: Option<Spot> = serde_json::from_str("null").unwrap();
        assert!(n.is_none());
    }
}
