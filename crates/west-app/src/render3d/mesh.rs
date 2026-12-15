//! Dörtgen ağı ve kutu üreticisi

use glam::{Mat4, Vec2, Vec3};

pub const FACE_TOP: u8 = 0;
pub const FACE_BOTTOM: u8 = 1;
pub const FACE_RIGHT: u8 = 2; // oyuncunun sağı (-X)
pub const FACE_FRONT: u8 = 3; // +Z
pub const FACE_LEFT: u8 = 4; // oyuncunun solu (+X)
pub const FACE_BACK: u8 = 5;

/// Köşe sırası: ekranda sol-üst, sağ-üst, sağ-alt, sol-alt (dıştan bakınca)
#[derive(Clone, Copy, Debug)]
pub struct Quad {
    pub v: [Vec3; 4],
    /// Doku koordinatı (piksel cinsinden, doku uzayı)
    pub uv: [Vec2; 4],
    pub tex: u8,
    pub part: u8,
    pub face: u8,
    pub layer: u8,
    pub normal: Vec3,
}

impl Quad {
    pub fn new(v: [Vec3; 4], uv: [Vec2; 4], tex: u8, part: u8, face: u8, layer: u8) -> Self {
        let mut q = Self { v, uv, tex, part, face, layer, normal: Vec3::Z };
        q.normal = q.compute_normal();
        q
    }

    fn compute_normal(&self) -> Vec3 {
        (self.v[3] - self.v[0]).cross(self.v[1] - self.v[0]).normalize_or_zero()
    }

    pub fn transformed(&self, m: &Mat4) -> Quad {
        let mut q = *self;
        for i in 0..4 {
            q.v[i] = m.transform_point3(self.v[i]);
        }
        q.normal = q.compute_normal();
        q
    }
}

#[derive(Clone, Default, Debug)]
pub struct Mesh {
    pub quads: Vec<Quad>,
}

impl Mesh {
    pub fn transformed(&self, m: &Mat4) -> Mesh {
        Mesh { quads: self.quads.iter().map(|q| q.transformed(m)).collect() }
    }
}

/// Minecraft kutu UV düzenine göre dokulanmış kutu
#[derive(Clone, Copy, Debug)]
pub struct Cuboid {
    pub center: Vec3,
    /// Geometri boyutu (genişlik, yükseklik, derinlik)
    pub size: Vec3,
    /// Doku başlangıcı ve doku boyutu (w, h, d) piksel
    pub u: f32,
    pub v: f32,
    pub tw: f32,
    pub th: f32,
    pub td: f32,
    pub tex: u8,
    pub part: u8,
    pub layer: u8,
}

impl Cuboid {
    pub fn new(center: Vec3, size: Vec3) -> Self {
        Self { center, size, u: 0.0, v: 0.0, tw: size.x, th: size.y, td: size.z, tex: 0, part: 0, layer: 0 }
    }
    /// Doku konumu ve doku kutusu boyutu
    pub fn uv(mut self, u: f32, v: f32, w: f32, h: f32, d: f32) -> Self {
        self.u = u;
        self.v = v;
        self.tw = w;
        self.th = h;
        self.td = d;
        self
    }
    pub fn tex(mut self, t: u8) -> Self {
        self.tex = t;
        self
    }
    pub fn part(mut self, p: u8, layer: u8) -> Self {
        self.part = p;
        self.layer = layer;
        self
    }

    /// Altı yüz (üst, alt, sağ, ön, sol, arka sırasıyla)
    pub fn quads(&self) -> [Quad; 6] {
        let (hx, hy, hz) = (self.size.x / 2.0, self.size.y / 2.0, self.size.z / 2.0);
        let c = self.center;
        let p = |x: f32, y: f32, z: f32| c + Vec3::new(x, y, z);
        let (u, v, w, h, d) = (self.u, self.v, self.tw, self.th, self.td);
        // doku dikdörtgeninin dört köşesi: sol-üst, sağ-üst, sağ-alt, sol-alt
        let rect = |x: f32, y: f32, rw: f32, rh: f32| [Vec2::new(x, y), Vec2::new(x + rw, y), Vec2::new(x + rw, y + rh), Vec2::new(x, y + rh)];
        let mk = |verts: [Vec3; 4], uv: [Vec2; 4], face: u8| Quad::new(verts, uv, self.tex, self.part, face, self.layer);
        [
            mk([p(-hx, hy, -hz), p(hx, hy, -hz), p(hx, hy, hz), p(-hx, hy, hz)], rect(u + d, v, w, d), FACE_TOP),
            // alt yüz dokuda dikey çevrik durur: üst kenar ön tarafta
            mk([p(-hx, -hy, hz), p(hx, -hy, hz), p(hx, -hy, -hz), p(-hx, -hy, -hz)], rect(u + d + w, v, w, d), FACE_BOTTOM),
            mk([p(-hx, hy, -hz), p(-hx, hy, hz), p(-hx, -hy, hz), p(-hx, -hy, -hz)], rect(u, v + d, d, h), FACE_RIGHT),
            mk([p(-hx, hy, hz), p(hx, hy, hz), p(hx, -hy, hz), p(-hx, -hy, hz)], rect(u + d, v + d, w, h), FACE_FRONT),
            mk([p(hx, hy, hz), p(hx, hy, -hz), p(hx, -hy, -hz), p(hx, -hy, hz)], rect(u + d + w, v + d, d, h), FACE_LEFT),
            mk([p(hx, hy, -hz), p(-hx, hy, -hz), p(-hx, -hy, -hz), p(hx, -hy, -hz)], rect(u + 2.0 * d + w, v + d, w, h), FACE_BACK),
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normals_point_outward() {
        let c = Cuboid::new(Vec3::new(3.0, 5.0, -2.0), Vec3::new(8.0, 12.0, 4.0));
        for q in c.quads() {
            let mid = (q.v[0] + q.v[1] + q.v[2] + q.v[3]) / 4.0;
            assert!(q.normal.dot(mid - c.center) > 0.0, "yüz {} içe bakıyor", q.face);
        }
    }
}
