//! Ashi'nin ruh halleri ve pozları: `Ashi3D.tsx`'in birebir portu.
//!
//! Her ruh hali, her karede sıfırdan hesaplanan bir hedef poz üretir (`target`). Eklemler hedefe doğrudan atlamaz:
//! her kanal, ruh haline göre ayarlı bir yay-sönümleyiciyle (`Spring`) hedefe gider. Böylece canlı hareketlerde
//! hafif aşma/oturma, yavaş hareketlerde yumuşak akış ve kare hızından bağımsız davranış elde edilir.
//! Birim: oyuncu pikseli (1 birim = 1 doku pikseli), açılar radyan. Eksen kuralı `skin3d::player` ile aynıdır
//! (pozitif pitch uzvu arkaya savurur; sağ kolun dışa açılması için z negatiftir).

use glam::Vec3;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mood {
    Idle,
    Wave,
    Think,
    Search,
    Bonk,
    Celebrate,
    Sad,
    Sit,
    SitWave,
    SitCover,
    SitPeek,
    Run,
    Jump,
    Land,
    Held,
    Sleep,
    Eat,
    Scare,
    Ouch,
    Struggle,
}

impl Mood {
    pub fn from_key(k: &str) -> Mood {
        match k {
            "wave" => Mood::Wave,
            "think" => Mood::Think,
            "search" => Mood::Search,
            "bonk" => Mood::Bonk,
            "celebrate" | "happy" => Mood::Celebrate,
            "sad" => Mood::Sad,
            "sit" => Mood::Sit,
            "sit-wave" => Mood::SitWave,
            "sit-cover" => Mood::SitCover,
            "sit-peek" => Mood::SitPeek,
            "run" => Mood::Run,
            "jump" => Mood::Jump,
            "land" => Mood::Land,
            "held" => Mood::Held,
            "sleep" => Mood::Sleep,
            "eat" => Mood::Eat,
            "scare" => Mood::Scare,
            "ouch" => Mood::Ouch,
            "struggle" => Mood::Struggle,
            _ => Mood::Idle,
        }
    }

    /// Basamakta oturan ruh halleri (bacaklar öne uzanır)
    pub fn seated(self) -> bool {
        matches!(self, Mood::Sit | Mood::SitWave | Mood::SitCover | Mood::SitPeek | Mood::Sleep | Mood::Eat | Mood::Scare | Mood::Land)
    }

    /// Yay ayarı: (doğal frekans, sönüm). Sönüm 1'in altı = aşar/yaylanır.
    pub fn spring(self) -> (f32, f32) {
        match self {
            Mood::SitCover => (24.0, 0.85),
            Mood::SitPeek => (5.5, 1.0),
            Mood::Run => (30.0, 1.0),
            Mood::Jump => (22.0, 0.6),
            Mood::Land => (26.0, 0.55),
            Mood::Bonk => (30.0, 0.75),
            Mood::Wave | Mood::SitWave => (16.0, 0.6),
            Mood::Celebrate => (20.0, 0.6),
            Mood::Sad => (8.0, 1.0),
            Mood::Sleep => (6.0, 1.0),
            Mood::Eat => (14.0, 0.8),
            Mood::Scare | Mood::Ouch => (34.0, 0.45),
            Mood::Struggle => (24.0, 0.5),
            Mood::Held => (18.0, 0.55),
            Mood::Think => (10.0, 0.9),
            _ => (14.0, 0.85),
        }
    }

    /// Kafanın imleci izleme payı (0 = izlemez)
    pub fn look_gain(self) -> f32 {
        match self {
            Mood::Idle | Mood::Sit => 1.0,
            Mood::Eat | Mood::Sad => 0.25,
            Mood::SitWave => 0.6,
            Mood::Wave => 0.55,
            Mood::Think => 0.3,
            _ => 0.0,
        }
    }
}

/// Bir karedeki tüm kanallar: 6 eklem (baş, gövde, sağ kol, sol kol, sağ bacak, sol bacak) + kök konum/dönüş/ölçek
#[derive(Clone, Copy, Debug)]
pub struct Rig {
    pub head: Vec3,
    pub body: Vec3,
    pub r_arm: Vec3,
    pub l_arm: Vec3,
    pub r_leg: Vec3,
    pub l_leg: Vec3,
    pub pos: Vec3,
    pub rot: Vec3,
    pub scale: Vec3,
}

pub const CHANNELS: usize = 27;

impl Rig {
    /// `reset()`: kollar hafifçe dışa açık, ölçek 1
    pub fn neutral() -> Rig {
        Rig {
            head: Vec3::ZERO,
            body: Vec3::ZERO,
            r_arm: Vec3::new(0.0, 0.0, -PI * 0.02),
            l_arm: Vec3::new(0.0, 0.0, PI * 0.02),
            r_leg: Vec3::ZERO,
            l_leg: Vec3::ZERO,
            pos: Vec3::ZERO,
            rot: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }

    pub fn to_array(&self) -> [f32; CHANNELS] {
        let mut o = [0.0; CHANNELS];
        for (i, v) in [self.head, self.body, self.r_arm, self.l_arm, self.r_leg, self.l_leg, self.pos, self.rot, self.scale].iter().enumerate() {
            o[i * 3] = v.x;
            o[i * 3 + 1] = v.y;
            o[i * 3 + 2] = v.z;
        }
        o
    }

    pub fn from_array(a: &[f32; CHANNELS]) -> Rig {
        let v = |i: usize| Vec3::new(a[i * 3], a[i * 3 + 1], a[i * 3 + 2]);
        Rig { head: v(0), body: v(1), r_arm: v(2), l_arm: v(3), r_leg: v(4), l_leg: v(5), pos: v(6), rot: v(7), scale: v(8) }
    }
}

/// Elde tutulan nesneler: büyüteç görünür mü, elmanın ölçeği (0 = gizli)
#[derive(Clone, Copy, Debug, Default)]
pub struct Props {
    pub lens: bool,
    pub apple: f32,
}

// ───────── yardımcılar ─────────
fn clamp(v: f32, a: f32, b: f32) -> f32 {
    v.min(b).max(a)
}
fn lerp(a: f32, b: f32, k: f32) -> f32 {
    a + (b - a) * k
}
fn smooth(a: f32, b: f32, v: f32) -> f32 {
    let k = clamp((v - a) / (b - a), 0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}
/// Anahtar kareler arasında yumuşak geçiş
fn kf(u: f32, keys: &[(f32, f32)]) -> f32 {
    if u <= keys[0].0 {
        return keys[0].1;
    }
    for i in 1..keys.len() {
        if u <= keys[i].0 {
            let (a, va) = keys[i - 1];
            let (b, vb) = keys[i];
            return lerp(va, vb, smooth(a, b, u));
        }
    }
    keys[keys.len() - 1].1
}
fn sin(x: f32) -> f32 {
    x.sin()
}
fn pow_pos_sin(x: f32, e: i32) -> f32 {
    x.sin().max(0.0).powi(e)
}

/// Ayakların yere basış çizgisi (model merkezinden aşağı)
pub const FOOT: f32 = 16.0;
/// Ezilme-uzama: ayaklar yerde kalacak biçimde dikey ölçek (hacim yaklaşık korunur)
fn squash(p: &mut Rig, sy: f32) {
    let sxz = 1.0 / sy.sqrt();
    p.scale = Vec3::new(sxz, sy, sxz);
    p.pos.y += FOOT * (sy - 1.0);
}

fn breathe(p: &mut Rig, t: f32, amount: f32) {
    let b = sin(t * 2.2) * 0.04 * amount;
    p.l_arm.z += b;
    p.r_arm.z -= b;
    p.head.x += sin(t * 1.1) * 0.03 * amount;
    p.pos.y += sin(t * 2.2) * 0.04 * amount;
}

fn sway(p: &mut Rig, t: f32, amount: f32) {
    p.rot.z += sin(t * 0.55) * 0.018 * amount;
    p.pos.x += sin(t * 0.55) * 0.18 * amount;
    p.body.y += sin(t * 0.45) * 0.03 * amount;
}

/// Sağ kolu havaya kaldırıp sallar. `r` 0→1: yükselme ilerlemesi
fn wave_arm(p: &mut Rig, t: f32, r: f32) {
    p.r_arm.x = lerp(p.r_arm.x, PI, r);
    p.r_arm.z = lerp(p.r_arm.z, sin(t * 7.5) * 0.45 - 0.25, r);
}

const SEAT_LEG_FWD: f32 = -1.3;

/// Basamakta oturuş: bacaklar basamağın ön kenarından öne ve biraz aşağı uzanır; sırayla sallanır
fn seat_legs(p: &mut Rig, mood: Mood, t: f32, lt: f32) {
    let amp = match mood {
        Mood::Sit => 0.15,
        Mood::SitWave => 0.24,
        Mood::SitCover => 0.05,
        Mood::SitPeek => 0.08,
        Mood::Eat => 0.09,
        Mood::Sleep => 0.02,
        Mood::Scare => 0.06,
        Mood::Land => 0.0,
        _ => 0.12,
    };
    let f = if mood == Mood::SitWave { 3.4 } else { 1.9 };
    let mut base = if mood == Mood::Sleep { -1.2 } else { SEAT_LEG_FWD };
    if mood == Mood::Scare {
        base -= 0.55 * kf(lt, &[(0.0, 0.0), (0.08, 1.0), (0.6, 0.3), (1.3, 0.0)]);
    }
    if mood == Mood::Land {
        base -= 0.35 * kf(lt, &[(0.0, 1.0), (0.12, 0.2), (0.3, 0.0)]);
    }
    let kick = if mood == Mood::Sit { pow_pos_sin(t * 0.9, 14) * 0.42 } else { 0.0 };
    p.l_leg.x = base + sin(t * f) * amp;
    p.r_leg.x = base + sin(t * f + PI) * amp - kick;
    p.l_leg.z = 0.05;
    p.r_leg.z = -0.05;
}

/// Basamağın üst yüzü ve ön kenarı (model merkezine göre)
pub const SEAT_Y: f32 = -6.0;

/// Ruh haline göre ham hedef poz (yay, imleç ve tıklama tepkisi öncesi)
fn raw(mood: Mood, t: f32, lt: f32, props: &mut Props) -> Rig {
    let mut p = Rig::neutral();
    let p = &mut p;
    match mood {
        Mood::Idle => {
            breathe(p, t, 1.0);
            sway(p, t, 1.0);
            let g = t % 10.0;
            let cycle = (t / 10.0).floor() as i32;
            p.head.y = sin(t * 0.6) * 0.18;
            if g > 4.0 && g < 5.6 {
                let e = kf((g - 4.0) / 1.6, &[(0.0, 0.0), (0.25, 1.0), (0.7, 1.0), (1.0, 0.0)]);
                let dir = if cycle % 2 != 0 { 1.0 } else { -1.0 };
                p.head.y += e * 0.55 * dir;
                p.head.x += e * 0.06;
            }
            if cycle % 2 == 1 && g > 8.0 && g < 9.8 {
                let e = kf((g - 8.0) / 1.8, &[(0.0, 0.0), (0.35, 1.0), (0.65, 1.0), (1.0, 0.0)]);
                p.l_arm.x = PI * 0.92 * e;
                p.r_arm.x = PI * 0.92 * e;
                p.l_arm.z = 0.18 * e;
                p.r_arm.z = -0.18 * e;
                p.head.x -= 0.28 * e;
                p.body.x = -0.1 * e;
                squash(p, 1.0 + 0.035 * e);
            }
        }
        Mood::Wave => {
            breathe(p, t, 0.5);
            let r = smooth(0.0, 0.4, lt);
            let hop = sin(t * 3.5).abs();
            wave_arm(p, t, r);
            p.l_arm.x = -0.12 * sin(t * 3.5);
            p.head.z = (sin(t * 1.5) * 0.08 + 0.1) * r;
            p.head.x -= 0.08 * r;
            p.body.y = sin(t * 1.75) * 0.1 * r;
            p.l_leg.x = sin(t * 3.5) * 0.1 * r;
            p.r_leg.x = -sin(t * 3.5) * 0.1 * r;
            p.pos.y += hop * 0.35 * r;
            squash(p, 1.0 - 0.02 * (1.0 - hop) * r);
        }
        Mood::Think => {
            breathe(p, t, 1.0);
            props.lens = true;
            let nod = pow_pos_sin(t * 1.26, 8);
            p.r_arm.x = -2.05 + sin(t * 6.0) * 0.025;
            p.r_arm.z = 0.55;
            p.l_arm.x = -0.85;
            p.l_arm.z = -0.5;
            p.head.z = -0.14 + sin(t * 0.45) * 0.08;
            p.head.x = 0.1 + sin(t * 1.3) * 0.04 + nod * 0.14;
            p.head.y = -0.25 + sin(t * 0.7) * 0.1;
            sway(p, t, 1.6);
            p.l_leg.x = sin(t * 0.9) * 0.05;
            p.r_leg.x = -sin(t * 0.9) * 0.05;
        }
        Mood::Search => {
            props.lens = true;
            let w = t * 6.0;
            let look = sin(t * 1.4);
            p.l_leg.x = sin(w) * 0.45;
            p.r_leg.x = -sin(w) * 0.45;
            p.l_arm.x = -sin(w) * 0.4;
            p.r_arm.x = -1.25 + sin(w * 0.5) * 0.08;
            p.r_arm.y = -0.2 + sin(t * 1.4 - 0.35) * 0.3;
            p.head.y = look * 0.55;
            p.head.x = 0.18 + sin(w * 2.0) * 0.02;
            p.body.y = sin(t * 1.4 - 0.5) * 0.2;
            p.body.x = 0.06;
            p.pos.y += sin(w).abs() * 0.3;
        }
        Mood::Bonk => {
            let u = (t % 1.3) / 1.3;
            let wind = kf(u, &[(0.0, 0.0), (0.28, 1.0), (0.34, 1.0), (0.42, 0.0)]);
            let hit = kf(u, &[(0.0, 0.0), (0.3, 0.0), (0.4, 1.0), (0.62, 1.0), (0.85, 0.0)]);
            let shake = kf(u, &[(0.0, 0.0), (0.4, 0.0), (0.43, 1.0), (0.7, 0.0)]).max(0.0) * sin(t * 40.0);
            p.r_arm.x = wind * 0.9 - hit * 2.0;
            p.l_arm.x = 0.35 + wind * 0.3;
            p.body.y = -wind * 0.22 + hit * 0.3;
            p.body.x = -wind * 0.1 + hit * 0.08;
            p.head.y = hit * 0.2;
            p.head.x = hit * 0.1 + shake * 0.05;
            p.pos.z = -hit * 0.9;
            p.pos.x = shake * 0.12;
            squash(p, 1.0 - hit * 0.05);
        }
        Mood::Celebrate => {
            let period = 0.9;
            let idx = (t / period).floor() as i32;
            let u = (t % period) / period;
            let h = 4.0 * u * (1.0 - u);
            let land = kf(u, &[(0.0, 1.0), (0.12, 0.0), (1.0, 0.0)]);
            let launch = kf(u, &[(0.0, 0.0), (0.14, 0.0), (0.26, 1.0), (0.5, 0.0)]);
            p.pos.y += h * 1.3;
            let alt = if idx % 2 != 0 { 1.0 } else { -1.0 };
            p.l_arm.x = PI - 0.25 * alt;
            p.r_arm.x = PI + 0.25 * alt;
            p.l_arm.z = 0.35 + sin(t * 11.0) * 0.18;
            p.r_arm.z = -0.35 - sin(t * 11.0 + 1.0) * 0.18;
            p.l_leg.x = h * 0.4;
            p.r_leg.x = -h * 0.3;
            p.head.x = -0.2 + land * 0.2;
            p.head.z = sin(t * 5.5) * 0.1;
            if idx % 4 == 3 {
                p.rot.y = smooth(0.05, 0.95, u) * PI * 2.0;
            }
            squash(p, 1.0 - land * 0.1 + launch * 0.07);
        }
        Mood::Sit => {
            breathe(p, t, 1.0);
            let kick = pow_pos_sin(t * 0.9, 14);
            p.r_leg.x = -PI / 2.0 + sin(t * 1.7) * 0.12 + kick * 0.5;
            p.l_leg.x = -PI / 2.0 + sin(t * 1.7 + 1.4) * 0.12;
            p.head.y = sin(t * 0.6) * 0.2;
            p.head.z = sin(t * 0.4) * 0.05;
            let g = t % 9.0;
            if g > 5.0 && g < 8.0 {
                let e = kf((g - 5.0) / 3.0, &[(0.0, 0.0), (0.18, 1.0), (0.5, 1.0), (0.62, -1.0), (0.85, -1.0), (1.0, 0.0)]);
                p.head.y += e * 0.5;
                p.head.x += e.abs() * 0.05;
            }
            p.r_arm.x = -0.25 + sin(t * 1.7) * 0.03;
            p.l_arm.x = -0.25;
            p.body.y = sin(t * 0.5) * 0.05;
        }
        Mood::SitCover => {
            let b = sin(t * 2.2);
            p.r_leg.x = -PI / 2.0 + sin(t * 1.7) * 0.05;
            p.l_leg.x = -PI / 2.0 + sin(t * 1.7 + 1.4) * 0.05;
            p.head.x = 0.12 + b * 0.015;
            p.r_arm.x = -2.55 + b * 0.03;
            p.r_arm.z = 0.55;
            p.l_arm.x = -2.55 + b * 0.03;
            p.l_arm.z = -0.55;
            p.rot.z = sin(t * 0.8) * 0.02;
            p.pos.y += b * 0.1;
        }
        Mood::SitPeek => {
            let giggle = pow_pos_sin(t * 0.7, 8) * sin(t * 28.0);
            p.r_leg.x = -PI / 2.0 + sin(t * 2.4) * 0.07;
            p.l_leg.x = -PI / 2.0 + sin(t * 2.4 + 1.4) * 0.07;
            p.head.x = 0.42 + sin(t * 0.9) * 0.03;
            p.head.y = -0.18 + sin(t * 0.8) * 0.04;
            p.r_arm.x = -0.95;
            p.r_arm.z = 0.35 + sin(t * 2.0) * 0.03;
            p.l_arm.x = -2.25;
            p.l_arm.z = -0.3 + sin(t * 3.1) * 0.05;
            p.pos.y += giggle * 0.08;
            p.rot.z = giggle * 0.015;
        }
        Mood::SitWave => {
            let r = smooth(0.0, 0.4, lt);
            p.r_leg.x = -PI / 2.0 + sin(t * 2.2) * 0.18;
            p.l_leg.x = -PI / 2.0 + sin(t * 2.2 + 1.4) * 0.18;
            p.l_arm.x = -0.25;
            p.r_arm.x = -0.25;
            wave_arm(p, t, r);
            p.head.z = (sin(t * 1.5) * 0.08 + 0.1) * r;
            p.body.y = sin(t * 1.75) * 0.06 * r;
            p.pos.y += sin(t * 3.5).abs() * 0.12 * r;
        }
        Mood::Run => {
            let w = t * 14.0;
            p.r_leg.x = w.cos() * 1.25;
            p.l_leg.x = (w + PI).cos() * 1.25;
            p.r_arm.x = (w + PI).cos() * 1.4;
            p.l_arm.x = w.cos() * 1.4;
            p.r_arm.z = -0.16;
            p.l_arm.z = 0.16;
            p.body.x = 0.22;
            p.body.y = w.cos() * 0.18;
            p.head.y = -w.cos() * 0.12;
            p.head.x = -0.14 + sin(w * 2.0) * 0.03;
            p.rot.z = sin(w) * 0.03;
            p.pos.y += w.cos().abs() * 1.2;
            squash(p, 1.0 - 0.03 * w.cos().powi(2));
        }
        Mood::Jump => {
            let u = lt;
            let crouch = kf(u, &[(0.0, 0.0), (0.09, 1.0), (0.15, 0.0)]);
            let air = smooth(0.08, 0.26, u);
            p.r_arm.x = lerp(0.7, -2.6, air) + crouch * 0.4;
            p.l_arm.x = lerp(0.7, -2.6, air) + crouch * 0.4;
            p.r_arm.z = lerp(0.0, -0.35, air);
            p.l_arm.z = lerp(0.0, 0.35, air);
            p.r_leg.x = lerp(0.0, -0.7, smooth(0.3, 0.5, u));
            p.l_leg.x = lerp(0.0, 0.35, smooth(0.3, 0.5, u));
            p.head.x = crouch * 0.15 - air * 0.1;
            squash(p, 1.0 - crouch * 0.14 + kf(u, &[(0.1, 0.0), (0.22, 1.0), (0.5, 0.0)]) * 0.08);
        }
        Mood::Land => {
            let e = 1.0 - smooth(0.0, 0.3, lt);
            p.l_arm.x = 0.35 * e;
            p.r_arm.x = 0.35 * e;
            p.l_arm.z = 0.35 * e;
            p.r_arm.z = -0.35 * e;
            p.head.x = 0.12 * e;
            squash(p, 1.0 - 0.13 * e);
        }
        Mood::Held => {
            let f = sin(t * 7.0);
            p.l_arm.x = PI * 0.82 + f * 0.12;
            p.r_arm.x = PI * 0.82 - f * 0.12;
            p.l_arm.z = 0.35 + sin(t * 5.0) * 0.1;
            p.r_arm.z = -0.35 - sin(t * 5.0 + 1.0) * 0.1;
            p.l_leg.x = sin(t * 6.0) * 0.35;
            p.r_leg.x = -sin(t * 6.0) * 0.35;
            p.head.x = -0.1;
            p.head.z = sin(t * 3.0) * 0.08;
            p.rot.z = sin(t * 4.5) * 0.07;
            squash(p, 1.07);
        }
        Mood::Sleep => {
            let b = sin(t * 1.3);
            let nod = pow_pos_sin(t * 0.37, 12);
            p.r_leg.x = -PI / 2.0;
            p.l_leg.x = -PI / 2.0;
            p.head.x = 0.62 + b * 0.03 + nod * 0.18;
            p.head.y = 0.12;
            p.head.z = 0.1;
            p.body.x = 0.14 + b * 0.015;
            p.r_arm.x = -0.6;
            p.l_arm.x = -0.6;
            p.pos.y += b * 0.15 - 0.4;
            squash(p, 1.0 + b * 0.008);
        }
        Mood::Eat => {
            let u = lt;
            let r = smooth(0.0, 0.5, u);
            let per = 0.95;
            let bites = ((u - 0.5).max(0.0) / per).floor().min(3.0);
            let ph = ((u - 0.5).max(0.0) % per) / per;
            let to_mouth = kf(ph, &[(0.0, 0.4), (0.18, 1.0), (0.32, 1.0), (0.5, 0.3), (1.0, 0.4)]);
            let chew = if ph > 0.2 && ph < 0.8 && bites < 3.0 { sin(u * 24.0) * 0.05 } else { 0.0 };
            p.r_leg.x = -PI / 2.0 + sin(t * 1.7) * 0.06;
            p.l_leg.x = -PI / 2.0 + sin(t * 1.7 + 1.4) * 0.06;
            p.r_arm.x = lerp(-0.25, -1.75 - 0.4 * to_mouth, r);
            p.r_arm.z = lerp(-0.04, 0.45, r);
            p.l_arm.x = -0.25;
            p.head.x = 0.06 + chew + to_mouth * 0.08 * r;
            p.head.y = -0.08;
            let visible = u > 0.2 && bites < 3.0;
            let sz = 1.0 - bites * 0.3;
            props.apple = if visible { sz.max(0.2) * smooth(0.2, 0.5, u) } else { 0.0 };
        }
        Mood::Scare => {
            let u = lt;
            let k = (1.0 - u / 1.3).max(0.0);
            let burst = kf(u, &[(0.0, 0.0), (0.07, 1.0), (0.4, 0.65), (1.3, 0.15)]);
            let jit = sin(u * 60.0) * 0.07 * k;
            p.r_leg.x = -PI / 2.0 + burst * 0.25;
            p.l_leg.x = -PI / 2.0 + burst * 0.25;
            p.l_arm.x = PI * 0.8 * burst;
            p.r_arm.x = PI * 0.8 * burst;
            p.l_arm.z = 0.7 * burst + jit;
            p.r_arm.z = -0.7 * burst - jit;
            p.head.x = -0.38 * burst;
            p.head.y = jit * 2.0;
            p.body.x = -0.2 * burst;
            p.rot.z = jit * 0.6;
            p.pos.y += 6.0 * kf(u, &[(0.0, 0.0), (0.09, 1.0), (0.38, 0.0)]);
            squash(p, 1.0 + 0.14 * kf(u, &[(0.0, 0.0), (0.07, 1.0), (0.3, 0.0)]));
        }
        Mood::Ouch => {
            let u = lt;
            let k = (1.0 - u / 1.1).max(0.0);
            let jit = sin(u * 70.0) * 0.05 * k;
            p.l_arm.x = PI * 0.92;
            p.r_arm.x = PI * 0.92;
            p.l_arm.z = -0.3 + jit;
            p.r_arm.z = 0.3 - jit;
            p.head.x = 0.35 * k;
            p.head.z = 0.12 * k + jit;
            p.body.x = 0.18 * k;
            p.l_leg.x = 0.45 * k;
            p.r_leg.x = 0.25 * k;
            squash(p, 1.0 - 0.1 * kf(u, &[(0.0, 0.0), (0.05, 1.0), (0.3, 0.2), (1.0, 0.0)]));
        }
        Mood::Struggle => {
            p.l_arm.x = PI * 0.78 + sin(t * 19.0) * 0.55;
            p.r_arm.x = PI * 0.78 + sin(t * 19.0 + 2.4) * 0.55;
            p.l_arm.z = 0.55 + sin(t * 15.0) * 0.4;
            p.r_arm.z = -0.55 - sin(t * 15.0 + 1.0) * 0.4;
            p.l_leg.x = sin(t * 17.0) * 0.95;
            p.r_leg.x = sin(t * 17.0 + PI) * 0.95;
            p.l_leg.z = 0.15 + sin(t * 11.0) * 0.2;
            p.r_leg.z = -0.15 - sin(t * 11.0) * 0.2;
            p.head.y = sin(t * 21.0) * 0.3;
            p.head.x = -0.1;
            p.body.z = sin(t * 13.0) * 0.2;
            p.rot.z = sin(t * 9.0) * 0.1;
            squash(p, 1.05 + sin(t * 17.0) * 0.025);
        }
        Mood::Sad => {
            let sigh = sin(t * 0.55).max(0.0).powi(3);
            let shake = pow_pos_sin(t * 0.4 - 1.0, 6) * sin(t * 2.6);
            p.head.x = 0.45 + sigh * 0.1;
            p.head.y = sin(t * 0.5) * 0.1 + shake * 0.16;
            p.l_arm.z = 0.02;
            p.r_arm.z = -0.02;
            p.l_arm.x = 0.1 - sigh * 0.08;
            p.r_arm.x = 0.1 - sigh * 0.08;
            p.rot.z = sin(t * 0.8) * 0.03;
            p.pos.y += -0.3 + sigh * 0.1;
            squash(p, 1.0 - 0.02 * sigh);
        }
    }
    *p
}

/// Dışarıdan gelen etkiler (poz sonrası eklenir)
#[derive(Clone, Copy, Debug, Default)]
pub struct Extras {
    /// Basamak (oturma yeri) var mı
    pub ledge: bool,
    /// Tutulup savrulurken gövdenin eğimi (rad)
    pub tilt: f32,
    /// Kafanın imleç/bakış yönü (yatay, dikey) — zaten yumuşatılmış, [-1, 1]
    pub look: (f32, f32),
    /// Tıklama tepkisi ilerlemesi 0..1 (yok = None)
    pub react: Option<f32>,
}

/// Hedef poz: ruh hali + zaman (+ oturma, tutulma, bakış, tıklama tepkisi)
pub fn target(mood: Mood, t: f32, lt: f32, ex: &Extras) -> (Rig, Props) {
    let mut props = Props::default();
    let mut p = raw(mood, t, lt, &mut props);
    if ex.ledge && mood.seated() {
        seat_legs(&mut p, mood, t, lt);
        // Ezilme-uzama basamağa göre: ayaklar değil kalça yerinde kalır
        p.pos.y -= (FOOT + SEAT_Y) * (p.scale.y - 1.0);
        if mood == Mood::Sit {
            p.body.z += sin(t * 0.8) * 0.035;
            p.head.z += sin(t * 0.8 + 0.6) * 0.05;
            p.l_arm.x += sin(t * 2.1) * 0.08;
            p.r_arm.x += sin(t * 2.1 + 1.7) * 0.08;
            p.pos.y += sin(t * 1.05).abs() * 0.18;
        }
    }
    if matches!(mood, Mood::Held | Mood::Struggle | Mood::Ouch) {
        let th = ex.tilt;
        p.rot.z += th;
        p.pos.x += sin(th) * 14.0;
        p.pos.y += 3.0 * (1.0 - th.cos()) * 14.0;
    }
    let gain = mood.look_gain();
    p.head.y += gain * ex.look.0 * 0.55;
    p.head.x += gain * ex.look.1 * 0.28;
    if let Some(ru) = ex.react {
        if (0.0..1.0).contains(&ru) {
            let e = (ru * PI).sin();
            wave_arm(&mut p, t, e);
            p.pos.y += 4.0 * ru * (1.0 - ru) * 1.3;
            p.head.z += 0.12 * e;
            squash(&mut p, 1.0 + 0.04 * e);
        }
    }
    (p, props)
}

/// Kanal başına yay-sönümleyici (kare hızından bağımsız; en çok 1/120 sn'lik adımlarla)
#[derive(Clone, Debug)]
pub struct Spring {
    pub cur: [f32; CHANNELS],
    pub vel: [f32; CHANNELS],
    primed: bool,
}

impl Default for Spring {
    fn default() -> Self {
        Spring { cur: [0.0; CHANNELS], vel: [0.0; CHANNELS], primed: false }
    }
}

impl Spring {
    pub fn step(&mut self, tgt: &[f32; CHANNELS], dt: f32, w: f32, z: f32) {
        if !self.primed {
            self.cur = *tgt;
            self.vel = [0.0; CHANNELS];
            self.primed = true;
            return;
        }
        let steps = ((dt / (1.0 / 120.0)).ceil() as usize).max(1);
        let h = dt / steps as f32;
        for _ in 0..steps {
            for i in 0..CHANNELS {
                self.vel[i] += (w * w * (tgt[i] - self.cur[i]) - 2.0 * z * w * self.vel[i]) * h;
                self.cur[i] += self.vel[i] * h;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Mood; 20] = [
        Mood::Idle, Mood::Wave, Mood::Think, Mood::Search, Mood::Bonk, Mood::Celebrate, Mood::Sad, Mood::Sit, Mood::SitWave, Mood::SitCover,
        Mood::SitPeek, Mood::Run, Mood::Jump, Mood::Land, Mood::Held, Mood::Sleep, Mood::Eat, Mood::Scare, Mood::Ouch, Mood::Struggle,
    ];

    /// 0'dan 1'e basamak tepkisi: en büyük aşma oranı ve son değer
    fn step_response(w: f32, z: f32, fps: f32) -> (f32, f32) {
        let mut s = Spring::default();
        let mut tgt = [0.0f32; CHANNELS];
        s.step(&tgt, 1.0 / fps, w, z);
        tgt[0] = 1.0;
        let mut peak = 0.0f32;
        for _ in 0..(fps * 3.0) as usize {
            s.step(&tgt, 1.0 / fps, w, z);
            peak = peak.max(s.cur[0]);
        }
        (peak - 1.0, s.cur[0])
    }

    #[test]
    fn spring_converges_without_big_overshoot_for_calm_moods() {
        for m in [Mood::Idle, Mood::Sit, Mood::Sad, Mood::Sleep, Mood::SitPeek, Mood::Think, Mood::Run, Mood::Search] {
            let (w, z) = m.spring();
            for fps in [30.0, 60.0] {
                let (over, last) = step_response(w, z, fps);
                assert!(over <= 0.15, "{m:?} @{fps}: aşma {over}");
                assert!((last - 1.0).abs() < 0.01, "{m:?} @{fps}: yakınsamadı ({last})");
            }
        }
    }

    #[test]
    fn spring_lively_moods_still_settle() {
        for m in ALL {
            let (w, z) = m.spring();
            let (_, last) = step_response(w, z, 30.0);
            assert!((last - 1.0).abs() < 0.02, "{m:?}: yakınsamadı ({last})");
        }
    }

    #[test]
    fn spring_is_framerate_independent() {
        let (w, z) = Mood::Wave.spring();
        let (a, _) = step_response(w, z, 30.0);
        let (b, _) = step_response(w, z, 120.0);
        assert!((a - b).abs() < 0.05, "{a} vs {b}");
    }

    #[test]
    fn poses_are_finite_and_bounded() {
        for m in ALL {
            for i in 0..400 {
                let t = i as f32 * 0.05;
                let (rig, props) = target(m, t, t % 4.0, &Extras { ledge: true, ..Default::default() });
                for v in rig.to_array() {
                    assert!(v.is_finite() && v.abs() < 20.0, "{m:?} t={t}: {v}");
                }
                assert!(props.apple >= 0.0);
            }
        }
    }

    #[test]
    fn rig_roundtrip() {
        let (r, _) = target(Mood::Wave, 1.2, 1.2, &Extras::default());
        let r2 = Rig::from_array(&r.to_array());
        assert_eq!(r.r_arm, r2.r_arm);
        assert_eq!(r.scale, r2.scale);
    }

    #[test]
    fn apple_shrinks_while_eating() {
        let mut p = Props::default();
        let _ = raw(Mood::Eat, 0.0, 0.1, &mut p);
        assert_eq!(p.apple, 0.0);
        let _ = raw(Mood::Eat, 0.0, 1.0, &mut p);
        let a1 = p.apple;
        let _ = raw(Mood::Eat, 0.0, 2.6, &mut p);
        assert!(p.apple < a1 && p.apple > 0.0);
        let _ = raw(Mood::Eat, 0.0, 4.0, &mut p);
        assert_eq!(p.apple, 0.0);
    }
}
