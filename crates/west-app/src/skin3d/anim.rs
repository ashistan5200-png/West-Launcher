//! Animasyon ön ayarları: Durağan, Kahraman, Yürü, Koş, Selam, Eğil

use super::player::Pose;
use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anim {
    Idle,
    Hero,
    Walk,
    Run,
    Wave,
    Crouch,
}

impl Anim {
    pub const ALL: [Anim; 6] = [Anim::Idle, Anim::Hero, Anim::Walk, Anim::Run, Anim::Wave, Anim::Crouch];

    pub fn key(self) -> &'static str {
        match self {
            Anim::Idle => "idle",
            Anim::Hero => "pose",
            Anim::Walk => "walk",
            Anim::Run => "run",
            Anim::Wave => "wave",
            Anim::Crouch => "crouch",
        }
    }

    pub fn from_key(k: &str) -> Anim {
        match k {
            "pose" | "hero" => Anim::Hero,
            "walk" => Anim::Walk,
            "run" => Anim::Run,
            "wave" => Anim::Wave,
            "crouch" => Anim::Crouch,
            _ => Anim::Idle,
        }
    }
}

fn v(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x, y, z)
}

/// `t` saniye cinsinden animasyon zamanı
pub fn pose(a: Anim, t: f32) -> Pose {
    let mut p = Pose::default();
    match a {
        Anim::Idle => {
            let s = (t * 2.0).sin();
            p.head = v((t * 1.3).sin() * 0.03, (t * 0.7).sin() * 0.08, 0.0);
            p.r_arm = v(0.0, 0.0, -(0.06 + 0.03 * s));
            p.l_arm = v(0.0, 0.0, 0.06 + 0.03 * s);
            p.body = v(0.012 * s, 0.0, 0.0);
        }
        Anim::Hero => {
            let s = (t * 1.6).sin();
            p.head = v(-0.12, 0.0, 0.0);
            p.body = v(-0.03 + 0.01 * s, 0.0, 0.0);
            p.r_arm = v(0.15, 0.0, -0.42);
            p.l_arm = v(0.15, 0.0, 0.42);
            p.r_leg = v(0.0, 0.0, -0.14);
            p.l_leg = v(0.0, 0.0, 0.14);
            p.root = v(0.0, 0.3, 0.0);
        }
        Anim::Walk => {
            let ph = t * 6.5;
            let s = ph.sin();
            p.r_leg = v(0.7 * s, 0.0, 0.0);
            p.l_leg = v(-0.7 * s, 0.0, 0.0);
            p.r_arm = v(-0.6 * s, 0.0, -0.05);
            p.l_arm = v(0.6 * s, 0.0, 0.05);
            p.body = v(0.02, 0.1 * s, 0.0);
            p.head = v(0.0, -0.1 * s, 0.0);
            p.root = v(0.0, (ph * 2.0).cos().abs() * 0.5 - 0.5, 0.0);
        }
        Anim::Run => {
            let ph = t * 11.0;
            let s = ph.sin();
            p.r_leg = v(1.05 * s, 0.0, 0.0);
            p.l_leg = v(-1.05 * s, 0.0, 0.0);
            p.r_arm = v(-s, 0.0, -0.12);
            p.l_arm = v(1.0 * s, 0.0, 0.12);
            p.body = v(0.28, 0.14 * s, 0.0);
            p.head = v(-0.2, -0.14 * s, 0.0);
            p.root = v(0.0, (ph).sin().abs() * 1.6 - 0.6, 0.0);
        }
        Anim::Wave => {
            let s = (t * 7.0).sin();
            // sağ kol (oyuncunun sağı) yukarıda, sallanır
            p.r_arm = v(-2.65, 0.0, -0.25 + 0.4 * s);
            p.l_arm = v(0.0, 0.0, 0.07 + 0.02 * (t * 2.0).sin());
            p.head = v(0.0, -0.18, 0.08);
            p.body = v(0.0, 0.05, 0.0);
        }
        Anim::Crouch => {
            let s = (t * 2.0).sin();
            p.body = v(0.4 + 0.01 * s, 0.0, 0.0);
            p.head = v(-0.3, 0.0, 0.0);
            p.r_arm = v(-0.45, 0.0, -0.06);
            p.l_arm = v(-0.45, 0.0, 0.06);
            p.r_leg = v(-0.5, 0.0, 0.0);
            p.l_leg = v(-0.5, 0.0, 0.0);
            p.root = v(0.0, -2.0, -0.8);
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_roundtrip() {
        for a in Anim::ALL {
            assert_eq!(Anim::from_key(a.key()), a);
        }
    }

    #[test]
    fn walk_swings_legs_opposite() {
        let p = pose(Anim::Walk, 0.2);
        assert!((p.r_leg.x + p.l_leg.x).abs() < 1e-5);
        assert!(p.r_leg.x.abs() > 0.1);
    }
}
