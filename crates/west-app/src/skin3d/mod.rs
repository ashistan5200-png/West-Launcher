//! 3B skin oyuncusu ve animasyonları: Skinler sayfasındaki önizleme (`Viewer3D`), 30 kare/sn zamanlayıcıyla.

pub mod anim;
pub mod player;

use crate::render3d::{self, Camera, Frame, Scene, Shadow, Texture};
use crate::{App, Viewer3DState};
use anim::Anim;
use glam::Vec2;
use image::RgbaImage;
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode};
use std::cell::RefCell;
use std::time::{Duration, Instant};

/// Eski 64×32 (ya da farklı boyutlu) skin dokusunu 64×64 düzene çevirir; sol uzuvlar sağın aynası olur
pub fn upgrade_legacy(img: &RgbaImage) -> RgbaImage {
    use crate::skinedit::layout::{faces, SkinBox};
    use image::imageops::{resize, FilterType};
    let (w, h) = (img.width().max(1), img.height().max(1));
    if w == 64 && h == 64 {
        return img.clone();
    }
    let legacy = w == h * 2;
    let src = if legacy { resize(img, 64, 32, FilterType::Nearest) } else { resize(img, 64, 64, FilterType::Nearest) };
    let mut out = RgbaImage::new(64, 64);
    for (x, y, p) in src.enumerate_pixels() {
        out.put_pixel(x, y, *p);
    }
    if legacy {
        let mut copy = |from: SkinBox, to: SkinBox| {
            let (f, t) = (faces(&from), faces(&to));
            // sağ ve sol yan yüzler yer değiştirir
            let map = [0usize, 1, 4, 3, 2, 5];
            for (i, tr) in t.iter().enumerate() {
                let fr = f[map[i]];
                for dy in 0..tr.h {
                    for dx in 0..tr.w {
                        let p = *out.get_pixel(fr.x + (fr.w - 1 - dx), fr.y + dy);
                        out.put_pixel(tr.x + dx, tr.y + dy, p);
                    }
                }
            }
        };
        let sb = |u, v, w| SkinBox { part: 0, layer: 0, u, v, w, h: 12, d: 4 };
        copy(sb(0, 16, 4), sb(16, 48, 4));
        copy(sb(40, 16, 4), sb(32, 48, 4));
    }
    out
}

/// Tek çağrıda oyuncuyu çizer (kamera yörüngesi çağıranda)
pub fn render_player(tex: &Texture, opts: &player::Options, pose: &player::Pose, cam: Camera, w: u32, h: u32, ss: u32) -> Frame {
    let quads = player::build(opts, pose);
    let shadow = Shadow { ground: 0.0, center: Vec2::new(pose.root.x, pose.root.z), radius: Vec2::new(11.0, 7.5), opacity: 0.5 };
    let tex = std::slice::from_ref(tex);
    render3d::render(&Scene { quads: &quads, textures: tex, camera: cam, shadow: Some(shadow), alpha_cut: 128 }, w, h, ss)
}

pub fn frame_image(f: &Frame) -> Image {
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&f.rgba, f.w, f.h))
}

struct Viewer {
    tex: Option<Texture>,
    slim: bool,
    anim: Anim,
    auto: bool,
    cam: Camera,
    /// mantıksal piksel
    size: (f32, f32),
    t0: Instant,
    last: Instant,
    timer: Option<Timer>,
}

const DEFAULT_YAW: f32 = 0.55;

fn default_cam() -> Camera {
    Camera { yaw: DEFAULT_YAW, pitch: 0.12, dist: 78.0, ..Camera::default() }
}

thread_local! {
    static VIEWER: RefCell<Viewer> = RefCell::new(Viewer {
        tex: None, slim: false, anim: Anim::Idle, auto: true, cam: default_cam(), size: (340.0, 344.0),
        t0: Instant::now(), last: Instant::now(), timer: None,
    });
}

/// Seçili skini önizlemeye yükler
pub fn set_skin(app: &App, png: &RgbaImage, slim: bool) {
    VIEWER.with(|v| {
        let mut v = v.borrow_mut();
        v.tex = Some(Texture::from_image(&upgrade_legacy(png)));
        v.slim = slim;
    });
    render_now(app, None);
}

pub fn clear(app: &App) {
    VIEWER.with(|v| v.borrow_mut().tex = None);
    app.global::<Viewer3DState>().set_frame(Image::default());
}

fn render_now(app: &App, t_override: Option<f32>) {
    let factor = app.window().scale_factor().clamp(1.0, 2.0);
    let ss = if factor < 1.5 { 2 } else { 1 };
    let frame = VIEWER.with(|v| {
        let v = v.borrow_mut();
        let tex = v.tex.as_ref()?;
        let t = t_override.unwrap_or_else(|| v.t0.elapsed().as_secs_f32());
        let pose = anim::pose(v.anim, t);
        let mut cam = v.cam;
        if t_override.is_some() && v.auto {
            cam.yaw += t * 0.5;
        }
        let w = ((v.size.0 * factor) as u32).clamp(32, 1400);
        let h = ((v.size.1 * factor) as u32).clamp(32, 1400);
        Some(render_player(tex, &player::Options::new(v.slim), &pose, cam, w, h, ss))
    });
    if let Some(f) = frame {
        app.global::<Viewer3DState>().set_frame(frame_image(&f));
    }
}

fn tick(app: &App) {
    if app.get_page() != 4 || app.global::<crate::SkinEditState>().get_open() {
        VIEWER.with(|v| v.borrow_mut().last = Instant::now());
        return;
    }
    VIEWER.with(|v| {
        let mut v = v.borrow_mut();
        let dt = v.last.elapsed().as_secs_f32().min(0.2);
        v.last = Instant::now();
        if v.auto {
            v.cam.yaw += dt * 0.5;
        }
    });
    render_now(app, None);
}

pub fn wire(app: &App) {
    let st = app.global::<Viewer3DState>();
    let weak = app.as_weak();
    st.on_drag(move |dx, dy| {
        VIEWER.with(|v| v.borrow_mut().cam.orbit(dx, dy));
        if let Some(a) = weak.upgrade() {
            render_now(&a, None);
        }
    });
    st.on_wheel(|d| VIEWER.with(|v| v.borrow_mut().cam.zoom(-d)));
    st.on_reset(|| {
        VIEWER.with(|v| v.borrow_mut().cam = default_cam());
    });
    st.on_resized(|w, h| {
        if w > 8.0 && h > 8.0 {
            VIEWER.with(|v| v.borrow_mut().size = (w, h));
        }
    });
    let weak = app.as_weak();
    st.on_anim_changed(move || {
        if let Some(a) = weak.upgrade() {
            let k = a.global::<Viewer3DState>().get_anim();
            VIEWER.with(|v| {
                let mut v = v.borrow_mut();
                v.anim = Anim::from_key(&k);
                v.t0 = Instant::now();
            });
            render_now(&a, None);
        }
    });
    let weak = app.as_weak();
    st.on_rotate_changed(move || {
        if let Some(a) = weak.upgrade() {
            let on = a.global::<Viewer3DState>().get_auto_rotate();
            VIEWER.with(|v| v.borrow_mut().auto = on);
        }
    });
    let timer = Timer::default();
    let weak = app.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(33), move || {
        if let Some(a) = weak.upgrade() {
            tick(&a);
        }
    });
    VIEWER.with(|v| v.borrow_mut().timer = Some(timer));
}

pub fn demo(_app: &App) {}

/// `WEST_ANIM` ve `WEST_T` ile 3B kareyi ayarlar
pub fn shot(app: &App, anim: &str, t: f32) {
    let st = app.global::<Viewer3DState>();
    st.set_anim(anim.into());
    VIEWER.with(|v| v.borrow_mut().anim = Anim::from_key(anim));
    render_now(app, Some(t));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::render3d::unpack_id;
    use glam::Vec3;
    use crate::skinedit::layout::{self, HEAD, INNER};

    fn demo_tex() -> Texture {
        Texture::from_image(&crate::skins::demo_skin(0))
    }

    #[test]
    fn legacy_upgrade_mirrors_limbs() {
        let mut old = RgbaImage::new(64, 32);
        // sağ bacak ön yüzün ilk sütunu kırmızı
        old.put_pixel(4, 20, image::Rgba([255, 0, 0, 255]));
        let up = upgrade_legacy(&old);
        assert_eq!(up.dimensions(), (64, 64));
        // sol bacak ön yüzü (20,52): ayna → son sütun
        assert_eq!(*up.get_pixel(20 + 3, 52), image::Rgba([255, 0, 0, 255]));
    }

    #[test]
    fn picking_head_front_center_hits_head_front_rect() {
        let tex = demo_tex();
        let cam = Camera { yaw: 0.0, pitch: 0.0, dist: 80.0, ..Camera::default() };
        let quads = player::build(&player::Options::new(false), &player::Pose::default());
        let scene = Scene { quads: &quads, textures: std::slice::from_ref(&tex), camera: cam, shadow: None, alpha_cut: 128 };
        let (w, h) = (200u32, 200u32);
        let ids = render3d::render_ids(&scene, w, h, false);
        // kafanın ortası: y=28 -> ekran
        let vp = cam.proj(1.0) * cam.view();
        let c = vp * Vec3::new(0.0, 28.0, 10.0).extend(1.0);
        let (sx, sy) = (((c.x / c.w) * 0.5 + 0.5) * w as f32, (0.5 - (c.y / c.w) * 0.5) * h as f32);
        let id = ids[(sy as u32 * w + sx as u32) as usize];
        let p = unpack_id(id).expect("kafa vurulmalı");
        assert_eq!(p.part, HEAD);
        assert_eq!(p.face, 3, "ön yüz");
        let (b, face, _) = layout::locate(false, p.x, p.y).unwrap();
        assert_eq!((b.part, face), (HEAD, 3));
        // alfa testsiz seçimde en önde dış katman olabilir; katman 0 ya da 1
        assert!(p.layer == INNER || p.layer == 1);
    }

    #[test]
    fn frame_time_is_reasonable() {
        let tex = demo_tex();
        let t = Instant::now();
        for _ in 0..5 {
            let _ = render_player(&tex, &player::Options::new(false), &anim::pose(Anim::Run, 0.3), default_cam(), 680, 688, 1);
        }
        let ms = t.elapsed().as_secs_f32() * 200.0;
        println!("kare süresi (hata ayıklama derlemesi, 680×688): {ms:.1} ms");
        assert!(ms < 400.0);
    }

    #[test]
    fn render_player_produces_pixels() {
        let f = render_player(&demo_tex(), &player::Options::new(true), &anim::pose(Anim::Walk, 0.3), default_cam(), 120, 160, 2);
        assert!(f.rgba.chunks(4).filter(|p| p[3] > 0).count() > 1000);
    }
}
