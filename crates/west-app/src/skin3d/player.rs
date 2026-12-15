//! Oyuncu modelinin geometrisi: 64×64 skin dokusundan 12 kutu (taban + dış katman), poza göre eklem dönüşleriyle.
//! Koordinatlar: birim = 1 doku pikseli, ayak y=0, ön yüz +Z, oyuncunun sağı -X.

use crate::render3d::mesh::{Cuboid, Quad};
use crate::skinedit::layout::{self, Hidden, BODY, HEAD, INNER, L_ARM, OUTER, R_ARM, R_LEG};
use glam::{Mat4, Quat, Vec3};

/// Eklem dönüşü: (pitch=X, yaw=Y, roll=Z) radyan. Pozitif pitch uzvu arkaya (-Z) savurur, gövdeyi öne eğer.
pub type Euler = Vec3;

#[derive(Clone, Copy, Debug, Default)]
pub struct Pose {
    pub head: Euler,
    pub body: Euler,
    pub r_arm: Euler,
    pub l_arm: Euler,
    pub r_leg: Euler,
    pub l_leg: Euler,
    /// Tüm modelin kayması
    pub root: Vec3,
    pub root_yaw: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub slim: bool,
    pub inner: bool,
    pub outer: bool,
    pub hidden: Hidden,
}

impl Options {
    pub fn new(slim: bool) -> Self {
        Self { slim, inner: true, outer: true, hidden: Hidden::default() }
    }
}

fn rot(e: Euler) -> Mat4 {
    Mat4::from_quat(Quat::from_euler(glam::EulerRot::YXZ, e.y, e.x, e.z))
}

fn about(pivot: Vec3, e: Euler) -> Mat4 {
    Mat4::from_translation(pivot) * rot(e) * Mat4::from_translation(-pivot)
}

const HIP: Vec3 = Vec3::new(0.0, 12.0, 0.0);
const NECK: Vec3 = Vec3::new(0.0, 24.0, 0.0);

/// Poz uygulanmış dünya uzayı dörtgenleri (doku 0)
pub fn build(opts: &Options, pose: &Pose) -> Vec<Quad> {
    let aw = if opts.slim { 3.0 } else { 4.0 };
    let arm_x = 4.0 + aw / 2.0;
    let root = Mat4::from_translation(pose.root) * Mat4::from_rotation_y(pose.root_yaw);
    let body_m = root * about(HIP, pose.body);
    let m_for = |part: u8| -> Mat4 {
        match part {
            HEAD => body_m * about(NECK, pose.head),
            BODY => body_m,
            R_ARM => body_m * about(Vec3::new(-arm_x, 22.0, 0.0), pose.r_arm),
            L_ARM => body_m * about(Vec3::new(arm_x, 22.0, 0.0), pose.l_arm),
            R_LEG => root * about(Vec3::new(-2.0, 12.0, 0.0), pose.r_leg),
            _ => root * about(Vec3::new(2.0, 12.0, 0.0), pose.l_leg),
        }
    };
    let center = |part: u8| match part {
        HEAD => Vec3::new(0.0, 28.0, 0.0),
        BODY => Vec3::new(0.0, 18.0, 0.0),
        R_ARM => Vec3::new(-arm_x, 18.0, 0.0),
        L_ARM => Vec3::new(arm_x, 18.0, 0.0),
        R_LEG => Vec3::new(-2.0, 6.0, 0.0),
        _ => Vec3::new(2.0, 6.0, 0.0),
    };
    let mut out = Vec::with_capacity(72);
    for b in layout::boxes(opts.slim) {
        let layer_on = if b.layer == INNER { opts.inner } else { opts.outer };
        if !layer_on || opts.hidden.parts[b.part as usize] {
            continue;
        }
        // dış katman: kafada +0.5, diğerlerinde +0.25 piksel şişirme
        let grow = if b.layer == OUTER { if b.part == HEAD { 1.0 } else { 0.5 } } else { 0.0 };
        let size = Vec3::new(b.w as f32 + grow, b.h as f32 + grow, b.d as f32 + grow);
        let cub = Cuboid::new(center(b.part), size).uv(b.u as f32, b.v as f32, b.w as f32, b.h as f32, b.d as f32).part(b.part, b.layer);
        let m = m_for(b.part);
        for q in cub.quads() {
            out.push(q.transformed(&m));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_all_quads() {
        let q = build(&Options::new(false), &Pose::default());
        assert_eq!(q.len(), 72);
        let mut o = Options::new(true);
        o.outer = false;
        assert_eq!(build(&o, &Pose::default()).len(), 36);
        o.hidden.parts[HEAD as usize] = true;
        assert_eq!(build(&o, &Pose::default()).len(), 30);
    }

    #[test]
    fn model_is_32_tall() {
        let q = build(&Options::new(false), &Pose::default());
        let top = q.iter().flat_map(|q| q.v).fold(f32::MIN, |m, v| m.max(v.y));
        let bot = q.iter().flat_map(|q| q.v).fold(f32::MAX, |m, v| m.min(v.y));
        assert!((bot + 0.25).abs() < 1e-3, "{bot}");
        assert!((top - 32.5).abs() < 1e-3, "{top}");
    }
}
