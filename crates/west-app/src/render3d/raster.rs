//! Z-tamponlu, perspektife doğru UV'li üçgen çizici

use super::camera::Camera;
use super::mesh::Quad;
use glam::{Mat4, Vec2, Vec3, Vec4};

/// Düz alfalı RGBA doku
#[derive(Clone, Debug)]
pub struct Texture {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
}

impl Texture {
    pub fn from_rgba(w: u32, h: u32, rgba: Vec<u8>) -> Self {
        debug_assert_eq!(rgba.len(), (w * h * 4) as usize);
        Self { w, h, rgba }
    }
    pub fn from_image(img: &image::RgbaImage) -> Self {
        Self { w: img.width(), h: img.height(), rgba: img.as_raw().clone() }
    }
    fn texel(&self, x: i32, y: i32) -> [u8; 4] {
        let x = x.clamp(0, self.w as i32 - 1) as usize;
        let y = y.clamp(0, self.h as i32 - 1) as usize;
        let i = (y * self.w as usize + x) * 4;
        [self.rgba[i], self.rgba[i + 1], self.rgba[i + 2], self.rgba[i + 3]]
    }
}

/// Zemine yumuşak gölge elipsi
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    /// Zemin düzlemi y değeri
    pub ground: f32,
    pub center: Vec2,
    pub radius: Vec2,
    pub opacity: f32,
}

impl Default for Shadow {
    fn default() -> Self {
        Self { ground: 0.0, center: Vec2::ZERO, radius: Vec2::new(11.0, 7.0), opacity: 0.45 }
    }
}

pub struct Scene<'a> {
    pub quads: &'a [Quad],
    pub textures: &'a [Texture],
    pub camera: Camera,
    pub shadow: Option<Shadow>,
    /// Bu alfanın altındaki doku pikselleri atılır (0 = alfa testi yok)
    pub alpha_cut: u8,
}

pub struct Frame {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub ids: Vec<u32>,
    /// 1/w (büyük = yakın), 0 = boş
    pub depth: Vec<f32>,
}

/// Seçim tamponundaki bir piksel: hangi parça/yüz/katman ve hangi doku pikseli
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pick {
    pub part: u8,
    pub face: u8,
    pub layer: u8,
    pub x: u32,
    pub y: u32,
}

const VALID: u32 = 1 << 31;

/// Düzen: [31] geçerli · [26] katman · [23..25] yüz · [20..22] parça · [10..19] y · [0..9] x
pub fn pack_id(part: u8, face: u8, layer: u8, x: u32, y: u32) -> u32 {
    VALID | ((layer as u32 & 1) << 26) | ((face as u32 & 7) << 23) | ((part as u32 & 7) << 20) | ((y & 0x3ff) << 10) | (x & 0x3ff)
}

pub fn unpack_id(id: u32) -> Option<Pick> {
    if id & VALID == 0 {
        return None;
    }
    Some(Pick { part: ((id >> 20) & 7) as u8, face: ((id >> 23) & 7) as u8, layer: ((id >> 26) & 1) as u8, x: id & 0x3ff, y: (id >> 10) & 0x3ff })
}

struct Buffers {
    color: Vec<u8>,
    ids: Vec<u32>,
    depth: Vec<f32>,
}

#[derive(Clone, Copy)]
struct Pv {
    x: f32,
    y: f32,
    iw: f32,
    u: f32,
    v: f32,
}

/// `ss` kat süper örnekleme ile çiz (1 ya da 2). Sonuç `w`×`h`; arka plan saydam.
pub fn render(scene: &Scene, w: u32, h: u32, ss: u32) -> Frame {
    let ss = ss.clamp(1, 3);
    let (bw, bh) = (w * ss, h * ss);
    let b = raster(scene, bw, bh, true, scene.alpha_cut);
    if ss == 1 {
        return Frame { w, h, rgba: b.color, ids: b.ids, depth: b.depth };
    }
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    let mut ids = vec![0u32; (w * h) as usize];
    let mut depth = vec![0f32; (w * h) as usize];
    let n = (ss * ss) as f32;
    for y in 0..h {
        for x in 0..w {
            let (mut r, mut g, mut bl, mut a) = (0f32, 0f32, 0f32, 0f32);
            let (mut best_d, mut best_id) = (0f32, 0u32);
            for sy in 0..ss {
                for sx in 0..ss {
                    let i = ((y * ss + sy) * bw + x * ss + sx) as usize;
                    let al = b.color[i * 4 + 3] as f32;
                    r += b.color[i * 4] as f32 * al;
                    g += b.color[i * 4 + 1] as f32 * al;
                    bl += b.color[i * 4 + 2] as f32 * al;
                    a += al;
                    if b.depth[i] > best_d {
                        best_d = b.depth[i];
                        best_id = b.ids[i];
                    }
                }
            }
            let o = (y * w + x) as usize;
            if a > 0.0 {
                rgba[o * 4] = (r / a) as u8;
                rgba[o * 4 + 1] = (g / a) as u8;
                rgba[o * 4 + 2] = (bl / a) as u8;
                rgba[o * 4 + 3] = (a / n) as u8;
            }
            ids[o] = best_id;
            depth[o] = best_d;
        }
    }
    Frame { w, h, rgba, ids, depth }
}

/// Yalnızca seçim tamponu: `alpha_test=false` ise saydam pikseller de seçilir (boş alana boyamak için)
pub fn render_ids(scene: &Scene, w: u32, h: u32, alpha_test: bool) -> Vec<u32> {
    raster(scene, w, h, false, if alpha_test { scene.alpha_cut } else { 0 }).ids
}

fn raster(scene: &Scene, w: u32, h: u32, want_color: bool, alpha_cut: u8) -> Buffers {
    let n = (w * h) as usize;
    let mut buf = Buffers { color: if want_color { vec![0u8; n * 4] } else { Vec::new() }, ids: vec![0u32; n], depth: vec![0f32; n] };
    if w == 0 || h == 0 {
        return buf;
    }
    let cam = &scene.camera;
    let view = cam.view();
    let vp: Mat4 = cam.proj(w as f32 / h as f32) * view;
    let eye = cam.eye();
    // ışık: kameraya göre sabit (soldan-yukarıdan-önden)
    let light = Vec3::new(-0.25, 0.35, 0.9).normalize();

    if want_color {
        if let Some(sh) = &scene.shadow {
            draw_shadow(&mut buf.color, w, h, &vp, eye, sh);
        }
    }

    for q in scene.quads {
        let mid = (q.v[0] + q.v[1] + q.v[2] + q.v[3]) * 0.25;
        if q.normal.dot(eye - mid) <= 0.0 {
            continue; // arka yüz
        }
        let Some(tex) = scene.textures.get(q.tex as usize) else { continue };
        let mut pv = [Pv { x: 0.0, y: 0.0, iw: 0.0, u: 0.0, v: 0.0 }; 4];
        let mut ok = true;
        #[allow(clippy::needless_range_loop)]
        for i in 0..4 {
            let c: Vec4 = vp * q.v[i].extend(1.0);
            if c.w < 0.5 {
                ok = false;
                break;
            }
            let iw = 1.0 / c.w;
            pv[i] = Pv { x: (c.x * iw * 0.5 + 0.5) * w as f32, y: (0.5 - c.y * iw * 0.5) * h as f32, iw, u: q.uv[i].x * iw, v: q.uv[i].y * iw };
        }
        if !ok {
            continue;
        }
        let n_view = view.transform_vector3(q.normal).normalize_or_zero();
        let shade = 0.62 + 0.38 * n_view.dot(light).max(0.0);
        let umin = q.uv.iter().map(|p| p.x).fold(f32::MAX, f32::min);
        let umax = q.uv.iter().map(|p| p.x).fold(f32::MIN, f32::max);
        let vmin = q.uv.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        let vmax = q.uv.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let ctx = TriCtx { w, h, tex, q, shade, alpha_cut, want_color, bounds: [umin, umax - 1e-3, vmin, vmax - 1e-3] };
        tri(&mut buf, &ctx, pv[0], pv[1], pv[2]);
        tri(&mut buf, &ctx, pv[0], pv[2], pv[3]);
    }
    buf
}

struct TriCtx<'a> {
    w: u32,
    h: u32,
    tex: &'a Texture,
    q: &'a Quad,
    shade: f32,
    alpha_cut: u8,
    want_color: bool,
    bounds: [f32; 4],
}

fn edge(a: &Pv, b: &Pv, px: f32, py: f32) -> f32 {
    (px - a.x) * (b.y - a.y) - (py - a.y) * (b.x - a.x)
}

fn tri(buf: &mut Buffers, c: &TriCtx, a: Pv, b: Pv, d: Pv) {
    let area = edge(&a, &b, d.x, d.y);
    if area.abs() < 1e-6 {
        return;
    }
    let minx = a.x.min(b.x).min(d.x).floor().max(0.0) as i32;
    let maxx = a.x.max(b.x).max(d.x).ceil().min(c.w as f32 - 1.0) as i32;
    let miny = a.y.min(b.y).min(d.y).floor().max(0.0) as i32;
    let maxy = a.y.max(b.y).max(d.y).ceil().min(c.h as f32 - 1.0) as i32;
    let inv = 1.0 / area;
    let eps = -1e-4;
    for y in miny..=maxy {
        let py = y as f32 + 0.5;
        for x in minx..=maxx {
            let px = x as f32 + 0.5;
            let w0 = edge(&b, &d, px, py) * inv;
            let w1 = edge(&d, &a, px, py) * inv;
            let w2 = edge(&a, &b, px, py) * inv;
            if w0 < eps || w1 < eps || w2 < eps {
                continue;
            }
            let iw = w0 * a.iw + w1 * b.iw + w2 * d.iw;
            let idx = (y as u32 * c.w + x as u32) as usize;
            if iw <= buf.depth[idx] {
                continue;
            }
            let u = ((w0 * a.u + w1 * b.u + w2 * d.u) / iw).clamp(c.bounds[0], c.bounds[1]);
            let v = ((w0 * a.v + w1 * b.v + w2 * d.v) / iw).clamp(c.bounds[2], c.bounds[3]);
            let (tx, ty) = (u.floor() as i32, v.floor() as i32);
            let t = c.tex.texel(tx, ty);
            if c.alpha_cut > 0 && t[3] < c.alpha_cut {
                continue;
            }
            buf.depth[idx] = iw;
            buf.ids[idx] = pack_id(c.q.part, c.q.face, c.q.layer, tx.max(0) as u32, ty.max(0) as u32);
            if c.want_color {
                let o = idx * 4;
                buf.color[o] = (t[0] as f32 * c.shade).min(255.0) as u8;
                buf.color[o + 1] = (t[1] as f32 * c.shade).min(255.0) as u8;
                buf.color[o + 2] = (t[2] as f32 * c.shade).min(255.0) as u8;
                buf.color[o + 3] = 255;
            }
        }
    }
}

fn draw_shadow(color: &mut [u8], w: u32, h: u32, vp: &Mat4, eye: Vec3, sh: &Shadow) {
    let inv = vp.inverse();
    // ekran sınırı: elipsin 16 noktasının izdüşümü
    let (mut minx, mut maxx, mut miny, mut maxy) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for i in 0..16 {
        let a = i as f32 / 16.0 * std::f32::consts::TAU;
        let p = Vec3::new(sh.center.x + a.cos() * sh.radius.x, sh.ground, sh.center.y + a.sin() * sh.radius.y);
        let c = *vp * p.extend(1.0);
        if c.w < 0.5 {
            return;
        }
        let (sx, sy) = ((c.x / c.w * 0.5 + 0.5) * w as f32, (0.5 - c.y / c.w * 0.5) * h as f32);
        minx = minx.min(sx);
        maxx = maxx.max(sx);
        miny = miny.min(sy);
        maxy = maxy.max(sy);
    }
    let (x0, x1) = (minx.floor().max(0.0) as u32, (maxx.ceil().min(w as f32 - 1.0)) as u32);
    let (y0, y1) = (miny.floor().max(0.0) as u32, (maxy.ceil().min(h as f32 - 1.0)) as u32);
    for y in y0..=y1 {
        for x in x0..=x1 {
            let ndc = Vec4::new((x as f32 + 0.5) / w as f32 * 2.0 - 1.0, 1.0 - (y as f32 + 0.5) / h as f32 * 2.0, 1.0, 1.0);
            let far = inv * ndc;
            let far = far.truncate() / far.w;
            let dir = (far - eye).normalize();
            if dir.y.abs() < 1e-5 {
                continue;
            }
            let t = (sh.ground - eye.y) / dir.y;
            if t <= 0.0 {
                continue;
            }
            let p = eye + dir * t;
            let e = ((p.x - sh.center.x) / sh.radius.x).powi(2) + ((p.z - sh.center.y) / sh.radius.y).powi(2);
            if e >= 1.0 {
                continue;
            }
            let k = ((1.0 - e) / 0.7).clamp(0.0, 1.0);
            let a = sh.opacity * k * k * (3.0 - 2.0 * k);
            let o = ((y * w + x) * 4) as usize;
            color[o] = 0;
            color[o + 1] = 0;
            color[o + 2] = 8;
            color[o + 3] = (a * 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render3d::mesh::{Cuboid, FACE_FRONT};

    fn solid(c: [u8; 4]) -> Texture {
        let mut rgba = Vec::new();
        for _ in 0..16 * 16 {
            rgba.extend_from_slice(&c);
        }
        Texture::from_rgba(16, 16, rgba)
    }

    #[test]
    fn id_roundtrip() {
        let id = pack_id(3, 5, 1, 63, 40);
        assert_eq!(unpack_id(id), Some(Pick { part: 3, face: 5, layer: 1, x: 63, y: 40 }));
        assert_eq!(unpack_id(0), None);
    }

    #[test]
    fn cube_center_pixel_and_depth() {
        let cube = Cuboid::new(Vec3::ZERO, Vec3::splat(10.0)).uv(0.0, 0.0, 4.0, 4.0, 4.0);
        let quads = cube.quads();
        let tex = [solid([200, 100, 50, 255])];
        let cam = Camera { yaw: 0.0, pitch: 0.0, dist: 60.0, target: Vec3::ZERO, ..Camera::default() };
        let scene = Scene { quads: &quads, textures: &tex, camera: cam, shadow: None, alpha_cut: 128 };
        let f = render(&scene, 64, 64, 1);
        let i = 32 * 64 + 32;
        assert_eq!(f.rgba[i * 4 + 3], 255);
        // ön yüz: gölge katsayısı 0.62..1.0 arası
        let r = f.rgba[i * 4] as f32 / 200.0;
        assert!((0.9..=1.0).contains(&r), "gölge {r}");
        assert_eq!(unpack_id(f.ids[i]).map(|p| p.face), Some(FACE_FRONT));
        // köşede hiçbir şey yok
        assert_eq!(f.rgba[3], 0);
        assert_eq!(f.ids[0], 0);
    }

    #[test]
    fn nearer_quad_wins_regardless_of_order() {
        let near = Cuboid::new(Vec3::new(0.0, 0.0, 6.0), Vec3::splat(6.0)).tex(0).quads();
        let far = Cuboid::new(Vec3::new(0.0, 0.0, -6.0), Vec3::splat(6.0)).tex(1).quads();
        let tex = [solid([255, 0, 0, 255]), solid([0, 255, 0, 255])];
        let cam = Camera { yaw: 0.0, pitch: 0.0, dist: 60.0, target: Vec3::ZERO, ..Camera::default() };
        for order in 0..2 {
            let mut q: Vec<Quad> = Vec::new();
            if order == 0 {
                q.extend(near);
                q.extend(far);
            } else {
                q.extend(far);
                q.extend(near);
            }
            let f = render(&Scene { quads: &q, textures: &tex, camera: cam, shadow: None, alpha_cut: 128 }, 64, 64, 1);
            let i = 32 * 64 + 32;
            assert!(f.rgba[i * 4] > 100 && f.rgba[i * 4 + 1] == 0, "yakın (kırmızı) küp önde olmalı, sıra {order}");
        }
    }

    #[test]
    fn alpha_cut_and_ids_without_alpha_test() {
        let cube = Cuboid::new(Vec3::ZERO, Vec3::splat(10.0)).uv(0.0, 0.0, 4.0, 4.0, 4.0).quads();
        let tex = [solid([255, 255, 255, 0])];
        let cam = Camera { yaw: 0.0, pitch: 0.0, dist: 60.0, target: Vec3::ZERO, ..Camera::default() };
        let scene = Scene { quads: &cube, textures: &tex, camera: cam, shadow: None, alpha_cut: 128 };
        let f = render(&scene, 32, 32, 1);
        assert_eq!(f.rgba[(16 * 32 + 16) * 4 + 3], 0);
        let ids = render_ids(&scene, 32, 32, false);
        assert!(unpack_id(ids[16 * 32 + 16]).is_some());
        let ids = render_ids(&scene, 32, 32, true);
        assert!(unpack_id(ids[16 * 32 + 16]).is_none());
    }

    #[test]
    fn supersample_keeps_size() {
        let cube = Cuboid::new(Vec3::ZERO, Vec3::splat(10.0)).quads();
        let tex = [solid([10, 20, 30, 255])];
        let scene = Scene { quads: &cube, textures: &tex, camera: Camera::default(), shadow: Some(Shadow::default()), alpha_cut: 128 };
        let f = render(&scene, 40, 30, 2);
        assert_eq!((f.rgba.len(), f.ids.len()), (40 * 30 * 4, 40 * 30));
    }
}
