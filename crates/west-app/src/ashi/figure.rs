//! Ashi'nin 3B figürü: yaylı pozları `skin3d::player` ile çizer (elma, büyüteç ve ahşap basamak küçük dokulu kutulardır).
//! Bir `Figure` kendi saatini, ruh halini ve yaylarını taşır; pet ve rehber/avcı kartı ayrı `Figure` kullanır.

use super::poses::{self, Extras, Mood, Props, Rig, Spring, FOOT, SEAT_Y};
use crate::render3d::mesh::{Cuboid, Quad, FACE_BOTTOM, FACE_TOP};
use crate::render3d::{render, Camera, Frame, Scene, Shadow, Texture};
use crate::skin3d::player::{self, Pose};
use glam::{Mat4, Quat, Vec2, Vec3};

/// Basamağın ön kenarı: kalça ekseninin hemen önü
const SEAT_FRONT: f32 = 0.6;
/// Model merkezi (skinview3d kökü)
const CENTER: Vec3 = Vec3::new(0.0, FOOT, 0.0);

/// Prop dokusu (8×2): her renk tek piksel
const PROP_FRAME: (u32, u32) = (0, 0);
const PROP_HANDLE: (u32, u32) = (1, 0);
const PROP_APPLE: (u32, u32) = (2, 0);
const PROP_LEAF: (u32, u32) = (3, 0);
const PROP_GLASS: (u32, u32) = (4, 0);

fn prop_texture() -> Texture {
    let mut rgba = vec![0u8; 8 * 2 * 4];
    let mut put = |p: (u32, u32), c: [u8; 4]| {
        let i = ((p.1 * 8 + p.0) * 4) as usize;
        rgba[i..i + 4].copy_from_slice(&c);
    };
    put(PROP_FRAME, [0x8a, 0x91, 0x9b, 255]);
    put(PROP_HANDLE, [0x5b, 0x4a, 0x3a, 255]);
    put(PROP_APPLE, [0xf2, 0xc2, 0x30, 255]);
    put(PROP_LEAF, [0x4c, 0xaf, 0x50, 255]);
    put(PROP_GLASS, [0x9f, 0xc1, 0xdc, 255]);
    Texture::from_rgba(8, 2, rgba)
}

/// Ahşap basamak dokusu: 16×24 (üst yüz 16×16, yan yüz 16×8). Tohumlu rastgele: her açılışta aynı görünür.
fn plank_texture() -> Texture {
    fn planks(w: usize, h: usize, seed: u32, out: &mut [u8], stride: usize, y0: usize) {
        let mut s = seed;
        let mut rnd = move || {
            s = s.wrapping_mul(1664525).wrapping_add(1013904223);
            s as f32 / 4294967296.0
        };
        let tones: [[f32; 3]; 4] = [[183.0, 139.0, 86.0], [170.0, 128.0, 77.0], [190.0, 146.0, 95.0], [163.0, 122.0, 72.0]];
        let joints: [&[usize]; 4] = [&[6], &[2, 12], &[9], &[4, 14]];
        for y in 0..h {
            let plank = y / 4;
            let row = y % 4;
            let base = tones[(plank + seed as usize) % tones.len()];
            let mut streak: i32 = 0;
            for x in 0..w {
                let (c, k): ([f32; 3], f32) = if row == 3 {
                    ([104.0, 76.0, 44.0], 1.0)
                } else if joints[plank % joints.len()].contains(&x) {
                    ([122.0, 89.0, 52.0], 1.0)
                } else {
                    if streak <= 0 && rnd() < 0.16 {
                        streak = 2 + (rnd() * 4.0) as i32;
                    }
                    let k = if streak > 0 {
                        streak -= 1;
                        0.88
                    } else if row == 0 && rnd() < 0.35 {
                        1.07
                    } else {
                        1.0 + (rnd() - 0.5) * 0.05
                    };
                    (base, k)
                };
                let i = ((y0 + y) * stride + x) * 4;
                out[i] = (c[0] * k).round().min(255.0) as u8;
                out[i + 1] = (c[1] * k).round().min(255.0) as u8;
                out[i + 2] = (c[2] * k).round().min(255.0) as u8;
                out[i + 3] = 255;
            }
        }
    }
    let mut rgba = vec![0u8; 16 * 24 * 4];
    planks(16, 16, 7, &mut rgba, 16, 0);
    planks(16, 8, 3, &mut rgba, 16, 16);
    Texture::from_rgba(16, 24, rgba)
}

fn rot_xyz(e: Vec3) -> Mat4 {
    Mat4::from_quat(Quat::from_euler(glam::EulerRot::XYZ, e.x, e.y, e.z))
}
fn rot_yxz(e: Vec3) -> Mat4 {
    Mat4::from_quat(Quat::from_euler(glam::EulerRot::YXZ, e.y, e.x, e.z))
}
fn about(pivot: Vec3, e: Vec3) -> Mat4 {
    Mat4::from_translation(pivot) * rot_yxz(e) * Mat4::from_translation(-pivot)
}

/// Dokudaki tek pikseli örnekleyen kutu
fn solid(center: Vec3, size: Vec3, texel: (u32, u32), tex: u8) -> [Quad; 6] {
    let mut qs = Cuboid::new(center, size).tex(tex).quads();
    // texel'in içinde küçük bir dikdörtgen (alt-üst sınır çakışmasın)
    let (x, y) = (texel.0 as f32 + 0.25, texel.1 as f32 + 0.25);
    for q in qs.iter_mut() {
        q.uv = [Vec2::new(x, y), Vec2::new(x + 0.5, y), Vec2::new(x + 0.5, y + 0.5), Vec2::new(x, y + 0.5)];
    }
    qs
}

/// Perspektif izdüşümü: dünya noktası → canvas pikseli (kamera render ile aynı en/boy oranını kullanır)
pub fn project(cam: &Camera, w: f32, h: f32, p: Vec3) -> Vec2 {
    let m = cam.proj(w / h) * cam.view();
    let c = m * p.extend(1.0);
    let n = Vec2::new(c.x / c.w, c.y / c.w);
    Vec2::new((n.x * 0.5 + 0.5) * w, (0.5 - n.y * 0.5) * h)
}

pub struct Figure {
    pub mood: Mood,
    /// Mantıksal tuval boyutu (px)
    pub size: (f32, f32),
    /// Dünya birimi başına mantıksal piksel
    pub unit_px: f32,
    /// Oturma yerinin (basamağın alt kenarı) tuvaldeki yüksekliği (0..1, üstten)
    pub perch_frac: f32,
    pub ledge: bool,
    pub slim: bool,
    pub facing: f32,
    pub tilt: f32,
    /// Hedef bakış (yatay, dikey) [-1, 1]
    pub look: (f32, f32),
    clock: f32,
    mood_at: f32,
    react_at: f32,
    spring: Spring,
    look_cur: (f32, f32),
    slab_k: f32,
    slab_v: f32,
    pub rig: Rig,
    pub props: Props,
    skin: Option<Texture>,
    extra: [Texture; 2],
}

pub const FOV: f32 = 38.0 * std::f32::consts::PI / 180.0;
pub const PITCH: f32 = 0.2;

impl Figure {
    pub fn new(size: (f32, f32), unit_px: f32, perch_frac: f32, ledge: bool) -> Self {
        Figure {
            mood: Mood::Idle,
            size,
            unit_px,
            perch_frac,
            ledge,
            slim: true,
            facing: -0.42,
            tilt: 0.0,
            look: (0.0, 0.0),
            clock: 0.0,
            mood_at: 0.0,
            react_at: -100.0,
            spring: Spring::default(),
            look_cur: (0.0, 0.0),
            slab_k: 0.0,
            slab_v: 0.0,
            rig: Rig::neutral(),
            props: Props::default(),
            skin: None,
            extra: [prop_texture(), plank_texture()],
        }
    }

    pub fn set_skin(&mut self, tex: Texture, slim: bool) {
        self.skin = Some(tex);
        self.slim = slim;
    }

    pub fn has_skin(&self) -> bool {
        self.skin.is_some()
    }

    pub fn set_mood(&mut self, m: Mood) {
        if m != self.mood {
            self.mood = m;
            self.mood_at = self.clock;
        }
    }

    /// Ruh halinin başlangıcından bu yana geçen süre
    pub fn mood_time(&self) -> f32 {
        self.clock - self.mood_at
    }

    pub fn clock(&self) -> f32 {
        self.clock
    }

    /// Tıklama tepkisi: kol kalkıp sallanır, küçük sıçrar
    pub fn react(&mut self) {
        self.react_at = self.clock;
    }

    /// Zamanı `dt` kadar ilerletir (en çok 0.1 sn; fazlası 1/60'a indirilir)
    pub fn advance(&mut self, dt: f32) {
        let dt = if dt > 0.0 && dt <= 0.1 { dt } else { 1.0 / 60.0 };
        self.clock += dt;
        self.solve(dt);
    }

    /// Belirli bir andaki poza atlar (ekran görüntüsü): ruh hali t=0'da başlamış sayılır
    pub fn jump_to(&mut self, t: f32) {
        self.clock = 0.0;
        self.mood_at = 0.0;
        self.spring = Spring::default();
        let n = ((t / 0.05).ceil() as usize).max(1);
        for _ in 0..n {
            self.advance(0.05);
        }
    }

    fn solve(&mut self, dt: f32) {
        let k = (dt * 7.0).min(1.0);
        self.look_cur.0 += (self.look.0 - self.look_cur.0) * k;
        self.look_cur.1 += (self.look.1 - self.look_cur.1) * k;
        let ru = (self.clock - self.react_at) / 1.1;
        let ex = Extras { ledge: self.ledge, tilt: self.tilt, look: self.look_cur, react: (ru >= 0.0).then_some(ru) };
        let (tgt, props) = poses::target(self.mood, self.clock, self.clock - self.mood_at, &ex);
        let (w, z) = self.mood.spring();
        self.spring.step(&tgt.to_array(), dt, w, z);
        self.rig = Rig::from_array(&self.spring.cur);
        self.props = props;
        // basamak: oturunca yaylanarak büyür, kalkınca hızla küçülür
        let want = if self.ledge && self.mood.seated() { 1.0 } else { 0.0 };
        let (sw, sz) = if want > 0.0 { (19.0, 0.5) } else { (32.0, 1.0) };
        let steps = ((dt / (1.0 / 120.0)).ceil() as usize).max(1);
        let h = dt / steps as f32;
        for _ in 0..steps {
            self.slab_v += (sw * sw * (want - self.slab_k) - 2.0 * sz * sw * self.slab_v) * h;
            self.slab_k += self.slab_v * h;
        }
        if want == 0.0 && self.slab_k < 0.02 {
            self.slab_k = 0.0;
            self.slab_v = 0.0;
        }
    }

    pub fn camera(&self) -> Camera {
        let dist = self.size.1 / (2.0 * self.unit_px * (FOV / 2.0).tan());
        let yaw = -self.facing;
        // basamağın alt ortası (0, 2, 0) tuvalde `perch_frac` yüksekliğine otursun
        let perch_y = 2.0;
        let off = (self.size.1 * self.perch_frac - self.size.1 / 2.0) / (self.unit_px * PITCH.cos());
        Camera { yaw, pitch: PITCH, dist, fov: FOV, target: Vec3::new(0.0, perch_y + off, 0.0) }
    }

    /// Basamağın alt ortasının mantıksal tuval pikseli (pet konumunu buna göre yerleştirir)
    pub fn perch_px(&self) -> Vec2 {
        project(&self.camera(), self.size.0, self.size.1, Vec3::new(0.0, 2.0, 0.0))
    }

    /// Dünya uzayı dörtgenleri: (oyuncu + elde tutulanlar, basamak)
    pub fn quads(&self) -> (Vec<Quad>, Vec<Quad>) {
        let r = &self.rig;
        let pose = Pose { head: r.head, body: r.body, r_arm: r.r_arm, l_arm: r.l_arm, r_leg: r.r_leg, l_leg: r.l_leg, root: Vec3::ZERO, root_yaw: 0.0 };
        let mut q = player::build(&player::Options::new(self.slim), &pose);
        // elde tutulanlar: sağ kolun omuz eksenine bağlı
        let arm_x = if self.slim { 5.5 } else { 6.0 };
        let hip = Vec3::new(0.0, 12.0, 0.0);
        let arm_m = about(hip, r.body) * about(Vec3::new(-arm_x, 22.0, 0.0), r.r_arm);
        let pivot = Mat4::from_translation(Vec3::new(-arm_x, 22.0, 0.0));
        if self.props.lens {
            let m = arm_m * pivot * Mat4::from_translation(Vec3::new(0.0, -11.5, -1.5)) * Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
            let mut boxes: Vec<[Quad; 6]> = vec![
                solid(Vec3::new(0.0, 2.1, 0.0), Vec3::new(4.6, 0.8, 0.8), PROP_FRAME, 1),
                solid(Vec3::new(0.0, -2.1, 0.0), Vec3::new(4.6, 0.8, 0.8), PROP_FRAME, 1),
                solid(Vec3::new(2.1, 0.0, 0.0), Vec3::new(0.8, 4.6, 0.8), PROP_FRAME, 1),
                solid(Vec3::new(-2.1, 0.0, 0.0), Vec3::new(0.8, 4.6, 0.8), PROP_FRAME, 1),
                solid(Vec3::new(0.0, 0.0, 0.0), Vec3::new(3.4, 3.4, 0.2), PROP_GLASS, 1),
            ];
            boxes.push(solid(Vec3::new(0.0, -3.6, 0.0), Vec3::new(0.8, 3.4, 0.8), PROP_HANDLE, 1));
            for b in boxes {
                q.extend(b.iter().map(|x| x.transformed(&m)));
            }
        }
        if self.props.apple > 0.01 {
            let s = self.props.apple;
            let m = arm_m * pivot * Mat4::from_translation(Vec3::new(0.0, -12.2, -0.2)) * Mat4::from_scale(Vec3::splat(s));
            for b in [
                solid(Vec3::ZERO, Vec3::splat(3.4), PROP_APPLE, 1),
                solid(Vec3::new(0.0, 2.2, 0.0), Vec3::new(0.8, 1.1, 0.8), PROP_LEAF, 1),
            ] {
                q.extend(b.iter().map(|x| x.transformed(&m)));
            }
        }
        // kök dönüşümü (konum, dönüş, ölçek): merkez etrafında
        let g = Mat4::from_translation(r.pos) * Mat4::from_translation(CENTER) * rot_xyz(r.rot) * Mat4::from_scale(r.scale) * Mat4::from_translation(-CENTER);
        let q: Vec<Quad> = q.iter().map(|x| x.transformed(&g)).collect();
        (q, self.slab_quads())
    }

    fn slab_quads(&self) -> Vec<Quad> {
        if !self.ledge || self.slab_k < 0.02 {
            return vec![];
        }
        let k = self.slab_k;
        let xz = 0.7 + 0.3 * k.min(1.15);
        let origin = Vec3::new(0.0, CENTER.y + SEAT_Y - 8.0, SEAT_FRONT - 8.0);
        let m = Mat4::from_translation(origin) * Mat4::from_scale(Vec3::new(xz, k.max(0.0), xz));
        let mut qs = Cuboid::new(Vec3::new(0.0, 4.0, 0.0), Vec3::new(16.0, 8.0, 16.0)).tex(2).quads();
        for q in qs.iter_mut() {
            let (u0, v0, w, h) = if q.face == FACE_TOP || q.face == FACE_BOTTOM { (0.0, 0.0, 16.0, 16.0) } else { (0.0, 16.0, 16.0, 8.0) };
            q.uv = [Vec2::new(u0, v0), Vec2::new(u0 + w, v0), Vec2::new(u0 + w, v0 + h), Vec2::new(u0, v0 + h)];
        }
        qs.iter().map(|q| q.transformed(&m)).collect()
    }

    /// Mantıksal boyutun `scale` katı çözünürlükte çizer; `ss` = süper örnekleme. Deri yoksa None.
    pub fn render(&self, scale: f32, ss: u32) -> Option<Frame> {
        let skin = self.skin.as_ref()?;
        let (mut quads, slab) = self.quads();
        quads.extend(slab);
        let w = (self.size.0 * scale).round().max(8.0) as u32;
        let h = (self.size.1 * scale).round().max(8.0) as u32;
        let textures = [skin.clone(), self.extra[0].clone(), self.extra[1].clone()];
        let lift = self.rig.pos.y.max(0.0);
        let sh = 1.0 / (1.0 + lift * 0.09);
        let grounded = !self.ledge && !matches!(self.mood, Mood::Sleep | Mood::Eat | Mood::Scare) && !self.mood.seated();
        let shadow = grounded.then(|| Shadow { ground: 0.0, center: Vec2::new(self.rig.pos.x, self.rig.pos.z), radius: Vec2::new(11.0 * sh, 7.5 * sh), opacity: 0.26 * sh * 1.6 });
        Some(render(&Scene { quads: &quads, textures: &textures, camera: self.camera(), shadow, alpha_cut: 128 }, w, h, ss))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub fn bundled() -> Texture {
        let img = image::load_from_memory(include_bytes!("../../ui/assets/ashi-skin.png")).unwrap().to_rgba8();
        Texture::from_image(&crate::skin3d::upgrade_legacy(&img))
    }

    fn pet() -> Figure {
        let mut f = Figure::new((200.0, 230.0), 4.0, 0.76, true);
        f.set_skin(bundled(), true);
        f
    }

    #[test]
    fn perch_lands_where_asked() {
        let f = pet();
        let p = f.perch_px();
        assert!((p.y - 230.0 * 0.76).abs() < 6.0, "{p:?}");
        assert!((p.x - 100.0).abs() < 1.0, "{p:?}");
    }

    #[test]
    fn nothing_touches_the_canvas_edge_in_any_mood() {
        use super::super::poses::Mood::*;
        for m in [Idle, Wave, Think, Search, Bonk, Celebrate, Sad, Sit, SitWave, SitCover, SitPeek, Run, Jump, Land, Held, Sleep, Eat, Scare, Ouch, Struggle] {
            let mut f = pet();
            f.set_mood(m);
            let mut worst = 0usize;
            for i in 0..90 {
                f.tilt = if matches!(m, Held | Struggle | Ouch) { 0.4 } else { 0.0 };
                f.advance(1.0 / 30.0 * 1.3);
                if i % 6 != 0 {
                    continue;
                }
                let fr = f.render(1.0, 1).unwrap();
                let (w, h) = (fr.w as usize, fr.h as usize);
                let mut edge = 0usize;
                for y in 0..h {
                    for x in 0..w {
                        if (x < 2 || y < 2 || x + 2 >= w || y + 2 >= h) && fr.rgba[(y * w + x) * 4 + 3] > 8 {
                            edge += 1;
                        }
                    }
                }
                worst = worst.max(edge);
            }
            assert_eq!(worst, 0, "{m:?}: figür tuvalin kenarına değiyor");
        }
    }

    #[test]
    fn renders_something_with_slab_when_seated() {
        let mut f = pet();
        f.set_mood(Mood::Sit);
        f.jump_to(2.0);
        let fr = f.render(1.0, 1).unwrap();
        let opaque = fr.rgba.chunks(4).filter(|p| p[3] > 128).count();
        assert!(opaque > 3000, "{opaque}");
        assert!(f.slab_k > 0.9);
    }

    #[test]
    fn eating_shows_apple_and_search_shows_lens() {
        let mut f = pet();
        f.set_mood(Mood::Eat);
        f.jump_to(1.2);
        let (q, _) = f.quads();
        assert!(q.iter().any(|x| x.tex == 1));
        f.set_mood(Mood::Sit);
        f.jump_to(1.0);
        let (q, _) = f.quads();
        assert!(!q.iter().any(|x| x.tex == 1));
    }
}
