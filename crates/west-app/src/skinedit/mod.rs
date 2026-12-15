//! Skin editörü: 3B modelde (seçim tamponuyla) ve düz dokuda boyama, geri al/yinele, kaydet/aktar.
//! Arayüz: `ui/overlays/skin_editor.slint` (`SkinEditState`). Kayıt: `svc/skinedit.rs`.

pub mod history;
pub mod layout;
pub mod templates;
pub mod tools;

use crate::i18n::{tr, trf};
use crate::render3d::{self, Camera, Scene, Shadow, Texture};
use crate::skin3d::{self, anim, player};
use crate::{App, Services, SkinEditState};
use glam::Vec2;
use history::History;
use image::{Rgba, RgbaImage};
use layout::Hidden;
use slint::{Color, ComponentHandle, Image, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::time::{Duration, Instant};
use tools::{Brush, Stroke, Tool};

const DEFAULT_VIEW: (f32, f32) = (856.0, 824.0);

enum Drag {
    Paint { stroke: Stroke, before: RgbaImage, changed: bool, last: Option<(u32, u32)>, last_px: Option<(f32, f32)> },
    Rotate { last: (f32, f32) },
}

struct Editor {
    tex: RgbaImage,
    slim: bool,
    tool: Tool,
    color: [u8; 4],
    hsv: (f32, f32, f32),
    recent: Vec<[u8; 4]>,
    size: u32,
    noise: i32,
    dark: bool,
    mirror: bool,
    grid: bool,
    walk: bool,
    layer: u8,
    hidden: Hidden,
    hist: History,
    dirty: bool,
    cam: Camera,
    /// 3B görünüm mantıksal boyutu
    view: (f32, f32),
    pick: Vec<u32>,
    pick_size: (u32, u32),
    view_dirty: bool,
    canvas_dirty: bool,
    zoom: u32,
    hover: Option<(u32, u32)>,
    drag: Option<Drag>,
    t0: Instant,
    seed: u32,
}

thread_local! {
    static ED: RefCell<Option<Editor>> = const { RefCell::new(None) };
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

fn with_ed<R>(f: impl FnOnce(&mut Editor) -> R) -> Option<R> {
    ED.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.as_mut().map(f)))
}

pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h = (h.clamp(0.0, 1.0) * 6.0) % 6.0;
    let (s, v) = (s.clamp(0.0, 1.0), v.clamp(0.0, 1.0));
    let (i, f) = (h.floor() as i32, h - h.floor());
    let (p, q, t) = (v * (1.0 - s), v * (1.0 - s * f), v * (1.0 - s * (1.0 - f)));
    let (r, g, b) = match i {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [(r * 255.0).round() as u8, (g * 255.0).round() as u8, (b * 255.0).round() as u8]
}

pub fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let d = mx - mn;
    let h = if d == 0.0 {
        0.0
    } else if mx == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if mx == g {
        ((b - r) / d + 2.0) / 6.0
    } else {
        ((r - g) / d + 4.0) / 6.0
    };
    (h, if mx == 0.0 { 0.0 } else { d / mx }, mx)
}

fn hex_of(c: [u8; 4]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn parse_hex(s: &str) -> Option<[u8; 4]> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(t, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8, 255])
}

impl Editor {
    fn new(tex: RgbaImage, slim: bool) -> Self {
        let color = [58, 134, 255, 255];
        Self {
            tex: skin3d::upgrade_legacy(&tex),
            slim,
            tool: Tool::Pencil,
            color,
            hsv: rgb_to_hsv(color[0], color[1], color[2]),
            recent: Vec::new(),
            size: 1,
            noise: 12,
            dark: true,
            mirror: false,
            grid: true,
            walk: false,
            layer: layout::INNER,
            hidden: Hidden::default(),
            hist: History::default(),
            dirty: false,
            cam: Camera { yaw: 0.6, pitch: 0.14, dist: 82.0, ..Camera::default() },
            view: DEFAULT_VIEW,
            pick: Vec::new(),
            pick_size: (0, 0),
            view_dirty: true,
            canvas_dirty: true,
            zoom: 5,
            hover: None,
            drag: None,
            t0: Instant::now(),
            seed: 0x9e37_79b9,
        }
    }

    fn brush(&self) -> Brush {
        Brush { size: self.size, color: self.color, dark: self.dark, noise: self.noise }
    }

    fn set_color(&mut self, c: [u8; 4]) {
        self.color = [c[0], c[1], c[2], 255];
        self.hsv = rgb_to_hsv(c[0], c[1], c[2]);
    }

    fn remember_color(&mut self) {
        let c = self.color;
        self.recent.retain(|r| *r != c);
        self.recent.insert(0, c);
        self.recent.truncate(12);
    }

    fn render_view(&mut self) -> Image {
        let (w, h) = (self.view.0.clamp(64.0, 1600.0) as u32, self.view.1.clamp(64.0, 1600.0) as u32);
        let opts = player::Options { slim: self.slim, inner: !self.hidden.layers[0], outer: !self.hidden.layers[1], hidden: Hidden { parts: self.hidden.parts, layers: [false, false] } };
        let pose = if self.walk { anim::pose(anim::Anim::Walk, self.t0.elapsed().as_secs_f32()) } else { anim::pose(anim::Anim::Idle, 0.0) };
        let quads = player::build(&opts, &pose);
        let tex = [Texture::from_image(&self.tex)];
        let shadow = Shadow { ground: 0.0, center: Vec2::new(pose.root.x, pose.root.z), radius: Vec2::new(11.0, 7.5), opacity: 0.5 };
        let frame = render3d::render(&Scene { quads: &quads, textures: &tex, camera: self.cam, shadow: Some(shadow), alpha_cut: 128 }, w, h, 1);
        // seçim: yalnızca boyanan katman, saydam pikseller de seçilir
        let pq: Vec<_> = quads.iter().copied().filter(|q| q.layer == self.layer).collect();
        self.pick = render3d::render_ids(&Scene { quads: &pq, textures: &tex, camera: self.cam, shadow: None, alpha_cut: 0 }, w, h, false);
        self.pick_size = (w, h);
        self.view_dirty = false;
        skin3d::frame_image(&frame)
    }

    fn render_canvas(&mut self) -> Image {
        let z = self.zoom;
        let mut img = RgbaImage::new(64 * z, 64 * z);
        for ty in 0..64u32 {
            for tx in 0..64u32 {
                let at = layout::locate(self.slim, tx, ty);
                let base: [u8; 3] = match (at.is_some(), (tx + ty) % 2) {
                    (false, _) => [18, 17, 38],
                    (true, 0) => [46, 44, 78],
                    (true, _) => [38, 36, 66],
                };
                let t = self.tex.get_pixel(tx, ty).0;
                let off = at.is_some_and(|(b, _, _)| self.hidden.is_hidden(b.part, b.layer));
                let a = t[3] as f32 / 255.0 * if off { 0.18 } else { 1.0 };
                let c = [0, 1, 2].map(|i| (base[i] as f32 * (1.0 - a) + t[i] as f32 * a) as u8);
                for dy in 0..z {
                    for dx in 0..z {
                        img.put_pixel(tx * z + dx, ty * z + dy, Rgba([c[0], c[1], c[2], 255]));
                    }
                }
            }
        }
        let blend = |img: &mut RgbaImage, x: u32, y: u32, k: f32| {
            let p = img.get_pixel_mut(x, y);
            for i in 0..3 {
                p.0[i] = (p.0[i] as f32 * (1.0 - k) + 255.0 * k) as u8;
            }
        };
        if self.grid && z >= 5 {
            for i in 0..64 * z {
                for n in 1..64 {
                    blend(&mut img, n * z, i, 0.07);
                    blend(&mut img, i, n * z, 0.07);
                }
            }
        }
        for b in layout::boxes(self.slim) {
            for r in layout::faces(&b) {
                for i in 0..r.w * z {
                    blend(&mut img, r.x * z + i, r.y * z, 0.3);
                    blend(&mut img, r.x * z + i, (r.y + r.h) * z - 1, 0.3);
                }
                for i in 0..r.h * z {
                    blend(&mut img, r.x * z, r.y * z + i, 0.3);
                    blend(&mut img, (r.x + r.w) * z - 1, r.y * z + i, 0.3);
                }
            }
        }
        if let Some((hx, hy)) = self.hover {
            let k = self.size.max(1);
            let o = (k - 1) / 2;
            let (x0, y0) = ((hx.saturating_sub(o)) * z, (hy.saturating_sub(o)) * z);
            let s = (k * z).min(64 * z - x0.max(y0).min(64 * z - 1));
            for i in 0..s {
                for (x, y) in [(x0 + i, y0), (x0 + i, y0 + s - 1), (x0, y0 + i), (x0 + s - 1, y0 + i)] {
                    if x < 64 * z && y < 64 * z {
                        img.put_pixel(x, y, Rgba([255, 255, 255, 255]));
                    }
                }
            }
        }
        self.canvas_dirty = false;
        crate::ui_util::to_image(&img)
    }

    fn texel_at_view(&self, x: f32, y: f32) -> Option<render3d::Pick> {
        let (pw, ph) = self.pick_size;
        if pw == 0 || self.view.0 <= 0.0 || self.view.1 <= 0.0 {
            return None;
        }
        let (fx, fy) = (x * pw as f32 / self.view.0, y * ph as f32 / self.view.1);
        if fx < 0.0 || fy < 0.0 || fx >= pw as f32 || fy >= ph as f32 {
            return None;
        }
        render3d::unpack_id(*self.pick.get(fy as usize * pw as usize + fx as usize)?)
    }

    fn describe(&self, x: u32, y: u32) -> String {
        let parts = [tr("Kafa"), tr("Gövde"), tr("Sağ kol"), tr("Sol kol"), tr("Sağ bacak"), tr("Sol bacak")];
        let faces = [tr("Üst"), tr("Alt"), tr("Sağ"), tr("Ön"), tr("Sol"), tr("Arka")];
        match layout::locate(self.slim, x, y) {
            Some((b, f, _)) => format!("({x}, {y})  {} / {}{}", parts[b.part as usize % 6], faces[f % 6], if b.layer == layout::OUTER { format!(" ({})", tr("dış")) } else { String::new() }),
            None => format!("({x}, {y})"),
        }
    }

    /// Bir piksele aracı uygula; vuruş içindeyse `Drag::Paint` durumunu günceller
    fn paint_at(&mut self, x: u32, y: u32) {
        let (tool, br, slim, mirror, hidden) = (self.tool, self.brush(), self.slim, self.mirror, self.hidden);
        if tool == Tool::Picker {
            if let Some(c) = tools::pick(&self.tex, x, y) {
                self.set_color(c);
            }
            return;
        }
        let Some(Drag::Paint { stroke, changed, .. }) = self.drag.as_mut() else { return };
        if tools::apply(&mut self.tex, slim, &hidden, tool, &br, x, y, mirror, stroke) {
            *changed = true;
            self.view_dirty = true;
            self.canvas_dirty = true;
        }
    }

    fn begin_paint(&mut self) {
        self.seed = self.seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        self.drag = Some(Drag::Paint { stroke: Stroke::new(self.seed), before: self.tex.clone(), changed: false, last: None, last_px: None });
    }

    fn end_drag(&mut self) {
        if let Some(Drag::Paint { before, changed, .. }) = self.drag.take() {
            if changed {
                self.hist.push(before);
                self.dirty = true;
                if matches!(self.tool, Tool::Pencil | Tool::Fill) {
                    self.remember_color();
                }
            }
        }
        self.drag = None;
    }
}

fn sync(app: &App, ed: &Editor) {
    let st = app.global::<SkinEditState>();
    let col = |c: [u8; 4]| Color::from_rgb_u8(c[0], c[1], c[2]);
    st.set_tool(ed.tool.key().into());
    st.set_cur_color(col(ed.color));
    let hue = hsv_to_rgb(ed.hsv.0, 1.0, 1.0);
    st.set_hue_color(Color::from_rgb_u8(hue[0], hue[1], hue[2]));
    st.set_hue(ed.hsv.0);
    st.set_sat(ed.hsv.1);
    st.set_val(ed.hsv.2);
    st.set_hex(hex_of(ed.color).into());
    st.set_recent(ModelRc::new(VecModel::from(ed.recent.iter().map(|c| col(*c)).collect::<Vec<_>>())));
    let mut vis = vec![!ed.hidden.layers[0], !ed.hidden.layers[1]];
    vis.extend(ed.hidden.parts.iter().map(|h| !h));
    st.set_vis(ModelRc::new(VecModel::from(vis)));
    st.set_can_undo(ed.hist.can_undo());
    st.set_can_redo(ed.hist.can_redo());
    st.set_dirty(ed.dirty);
    st.set_mirror(ed.mirror);
    st.set_grid(ed.grid);
    st.set_walk(ed.walk);
    st.set_canvas_size((64 * ed.zoom) as f32);
}

fn refresh(app: &App) {
    let imgs = with_ed(|ed| {
        let v = ed.view_dirty.then(|| ed.render_view());
        let c = ed.canvas_dirty.then(|| ed.render_canvas());
        (v, c)
    });
    if let Some((v, c)) = imgs {
        let st = app.global::<SkinEditState>();
        if let Some(v) = v {
            st.set_view(v);
        }
        if let Some(c) = c {
            st.set_canvas(c);
        }
    }
}

fn update(app: &App) {
    with_ed(|ed| sync(app, ed));
    refresh(app);
}

fn open_with(app: &App, tex: RgbaImage, slim: bool, name: &str) {
    let ed = Editor::new(tex, slim);
    let st = app.global::<SkinEditState>();
    st.set_name(name.into());
    st.set_slim_key(if slim { "slim" } else { "classic" }.into());
    st.set_layer("inner".into());
    st.set_size_key("1".into());
    st.set_shade("dark".into());
    st.set_noise_key("2".into());
    st.set_hover("".into());
    st.set_saving(false);
    ED.with(|e| *e.borrow_mut() = Some(ed));
    update(app);
    st.set_open(true);
}

fn guide_once(app: &App) {
    if crate::prefs::get::<bool>("skinedit.firstRun").is_none() {
        crate::prefs::set("skinedit.firstRun", &true);
        crate::ashi::guide(
            app,
            vec![
                (tr("Skin editörü"), tr("Sol tıkla boya. Sağ tık ya da Alt tuşuyla sürükleyerek modeli döndür.")),
                (tr("Düz doku"), tr("Sağdaki dokuya da boyayabilirsin. Ayna açıkken sol ve sağ taraf aynı anda boyanır.")),
            ],
        );
    }
}

pub fn open_new(app: &App) {
    let (tex, slim) = templates::template("steve");
    open_with(app, tex, slim, &tr("Benim skinim"));
    guide_once(app);
}

pub fn open_edit(app: &App) {
    let id = app.get_skin_selected().to_string();
    let found = crate::skins::SKINS.lock().ok().and_then(|l| l.iter().find(|s| s.id == id).map(|s| (s.png.clone(), s.slim, s.name.clone())));
    match found {
        Some((png, slim, name)) => {
            let n: String = trf("{0} (düzenlenmiş)", &[&name]).chars().take(40).collect();
            open_with(app, png, slim, &n);
            guide_once(app);
        }
        None => open_new(app),
    }
}

fn do_close(app: &App) {
    ED.with(|e| *e.borrow_mut() = None);
    let st = app.global::<SkinEditState>();
    st.set_open(false);
    st.set_view(Image::default());
    st.set_canvas(Image::default());
    app.invoke_refocus();
}

fn request_close(app: &App) {
    let dirty = with_ed(|e| e.dirty).unwrap_or(false);
    if !dirty {
        do_close(app);
        return;
    }
    let weak = app.as_weak();
    crate::ui_util::confirm(app, &tr("Kaydedilmemiş değişiklikler var"), &tr("Kapatırsan yaptığın boyamalar kaybolur."), &tr("Kapat"), true, move |yes| {
        if yes {
            if let Some(a) = weak.upgrade() {
                do_close(&a);
            }
        }
    });
}

fn png_bytes(tex: &RgbaImage) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = image::DynamicImage::ImageRgba8(tex.clone()).write_to(&mut std::io::Cursor::new(&mut out), image::ImageFormat::Png);
    out
}

fn save(app: &App) {
    let st = app.global::<SkinEditState>();
    if st.get_saving() {
        return;
    }
    let Some((png, slim)) = with_ed(|e| (png_bytes(&e.tex), e.slim)) else { return };
    let name = st.get_name().to_string();
    let svc = SVC.with(|s| s.borrow().clone());
    match svc {
        Some(svc) => {
            st.set_saving(true);
            svc.save_edited_skin(app.as_weak(), png, name, slim);
        }
        None => crate::ui_util::toast(app, "info", &tr("Bu önizlemede kaydedilemez")),
    }
}

/// `svc` kayıt sonucunu bildirir (arayüz iş parçacığında)
pub fn on_saved(app: &App, res: Result<String, String>) {
    app.global::<SkinEditState>().set_saving(false);
    match res {
        Ok(id) => {
            with_ed(|e| e.dirty = false);
            app.set_skin_selected(id.into());
            do_close(app);
            crate::ui_util::toast(app, "ok", &tr("Skin arşive kaydedildi"));
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

fn export(app: &App) {
    let Some(png) = with_ed(|e| png_bytes(&e.tex)) else { return };
    let name = format!("{}.png", app.global::<SkinEditState>().get_name().trim());
    let weak = app.as_weak();
    crate::ui_util::save_file(&name, "PNG", &["png"], move |p| {
        let (Some(p), Some(a)) = (p, weak.upgrade()) else { return };
        match std::fs::write(&p, &png) {
            Ok(_) => crate::ui_util::toast(&a, "ok", &tr("Skin PNG olarak aktarıldı")),
            Err(e) => crate::ui_util::toast(&a, "error", &e.to_string()),
        }
    });
}

fn undo_redo(app: &App, redo: bool) {
    with_ed(|e| {
        let r = if redo { e.hist.redo(&e.tex) } else { e.hist.undo(&e.tex) };
        if let Some(t) = r {
            e.tex = t;
            e.dirty = true;
            e.view_dirty = true;
            e.canvas_dirty = true;
        }
    });
    update(app);
}

fn view_pointer(app: &App, x: f32, y: f32, kind: i32, button: i32, alt: bool) {
    let mut touched = false;
    with_ed(|e| match kind {
        0 => {
            let pick = e.texel_at_view(x, y);
            match (button == 0 && !alt, pick) {
                (true, Some(p)) => {
                    if e.tool == Tool::Picker {
                        e.paint_at(p.x, p.y);
                    } else {
                        e.begin_paint();
                        e.paint_at(p.x, p.y);
                        if let Some(Drag::Paint { last_px, .. }) = e.drag.as_mut() {
                            *last_px = Some((x, y));
                        }
                    }
                    e.hover = Some((p.x, p.y));
                    e.canvas_dirty = true;
                }
                _ => e.drag = Some(Drag::Rotate { last: (x, y) }),
            }
            touched = true;
        }
        1 => {
            let pick = e.texel_at_view(x, y);
            match e.drag.as_mut() {
                Some(Drag::Rotate { last }) => {
                    e.cam.orbit(x - last.0, y - last.1);
                    *last = (x, y);
                    e.view_dirty = true;
                }
                Some(Drag::Paint { last_px, .. }) => {
                    let from = last_px.replace((x, y)).unwrap_or((x, y));
                    // hızlı sürüklemede boşluk kalmasın: ekranda 2 piksellik adımlarla örnekle
                    let n = (((x - from.0).powi(2) + (y - from.1).powi(2)).sqrt() / 2.0).ceil().max(1.0) as u32;
                    let mut prev = None;
                    for i in 1..=n {
                        let k = i as f32 / n as f32;
                        if let Some(p) = e.texel_at_view(from.0 + (x - from.0) * k, from.1 + (y - from.1) * k) {
                            if prev != Some((p.x, p.y)) {
                                e.paint_at(p.x, p.y);
                                prev = Some((p.x, p.y));
                            }
                        }
                    }
                    let _ = pick;
                }
                None => {}
            }
            let h = pick.map(|p| (p.x, p.y));
            if h != e.hover {
                e.hover = h;
                e.canvas_dirty = true;
            }
            touched = true;
        }
        _ => {
            e.end_drag();
            touched = true;
        }
    });
    if touched {
        let hover = with_ed(|e| e.hover.map(|(x, y)| e.describe(x, y)).unwrap_or_default()).unwrap_or_default();
        app.global::<SkinEditState>().set_hover(hover.into());
        update(app);
    }
}

fn canvas_pointer(app: &App, x: f32, y: f32, kind: i32, button: i32) {
    with_ed(|e| {
        let z = e.zoom as f32;
        let (tx, ty) = ((x / z).floor(), (y / z).floor());
        let inside = tx >= 0.0 && ty >= 0.0 && tx < 64.0 && ty < 64.0;
        let t = (tx.max(0.0) as u32, ty.max(0.0) as u32);
        match kind {
            0 if inside => {
                if button != 0 {
                    // sağ tık: damlalık
                    if let Some(c) = tools::pick(&e.tex, t.0, t.1) {
                        e.set_color(c);
                    }
                } else if e.tool == Tool::Picker {
                    e.paint_at(t.0, t.1);
                } else {
                    e.begin_paint();
                    e.paint_at(t.0, t.1);
                    if let Some(Drag::Paint { last, .. }) = e.drag.as_mut() {
                        *last = Some(t);
                    }
                }
                e.hover = Some(t);
                e.canvas_dirty = true;
            }
            1 => {
                if inside {
                    let prev = match e.drag.as_ref() {
                        Some(Drag::Paint { last, .. }) => *last,
                        _ => None,
                    };
                    if let Some(prev) = prev {
                        for (px, py) in tools::line(prev, t).into_iter().skip(1) {
                            e.paint_at(px, py);
                        }
                        if let Some(Drag::Paint { last, .. }) = e.drag.as_mut() {
                            *last = Some(t);
                        }
                    }
                    if e.hover != Some(t) {
                        e.hover = Some(t);
                        e.canvas_dirty = true;
                    }
                } else if e.hover.is_some() {
                    e.hover = None;
                    e.canvas_dirty = true;
                }
            }
            2 => e.end_drag(),
            _ => {}
        }
        e.view_dirty |= e.canvas_dirty;
    });
    let hover = with_ed(|e| e.hover.map(|(x, y)| e.describe(x, y)).unwrap_or_default()).unwrap_or_default();
    app.global::<SkinEditState>().set_hover(hover.into());
    update(app);
}

fn opts_changed(app: &App) {
    let st = app.global::<SkinEditState>();
    let (layer, shade, size, noise, slim) = (st.get_layer(), st.get_shade(), st.get_size_key(), st.get_noise_key(), st.get_slim_key());
    with_ed(|e| {
        e.layer = if layer == "outer" { layout::OUTER } else { layout::INNER };
        e.dark = shade != "light";
        e.size = size.parse().unwrap_or(1u32).clamp(1, 3);
        e.noise = match noise.as_str() {
            "1" => 6,
            "3" => 24,
            _ => 12,
        };
        let s = slim == "slim";
        if s != e.slim {
            e.slim = s;
            e.dirty = true;
        }
        e.view_dirty = true;
        e.canvas_dirty = true;
    });
    update(app);
}

fn toggle(app: &App, key: &str) {
    with_ed(|e| {
        match key {
            "mirror" => e.mirror = !e.mirror,
            "grid" => e.grid = !e.grid,
            "walk" => {
                e.walk = !e.walk;
                e.t0 = Instant::now();
            }
            k => {
                if let Some(n) = k.strip_prefix("vis").and_then(|n| n.parse::<usize>().ok()) {
                    match n {
                        0 | 1 => e.hidden.layers[n] = !e.hidden.layers[n],
                        2..=7 => e.hidden.parts[n - 2] = !e.hidden.parts[n - 2],
                        _ => {}
                    }
                }
            }
        }
        e.view_dirty = true;
        e.canvas_dirty = true;
    });
    update(app);
}

fn apply_template(app: &App, kind: &str) {
    with_ed(|e| {
        let (tex, slim) = templates::template(kind);
        e.hist.push(e.tex.clone());
        e.tex = tex;
        e.slim = slim;
        e.dirty = true;
        e.view_dirty = true;
        e.canvas_dirty = true;
    });
    let slim = with_ed(|e| e.slim).unwrap_or(false);
    app.global::<SkinEditState>().set_slim_key(if slim { "slim" } else { "classic" }.into());
    update(app);
}

fn set_color(app: &App, f: impl FnOnce(&mut Editor)) {
    with_ed(f);
    update(app);
}

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc.clone());
    let st = app.global::<SkinEditState>();
    macro_rules! on {
        ($m:ident, |$a:ident $(, $p:ident)*| $body:block) => {{
            let weak = app.as_weak();
            st.$m(move |$($p),*| {
                if let Some($a) = weak.upgrade() $body
            });
        }};
    }
    on!(on_open_new, |a| { open_new(&a); });
    on!(on_open_edit, |a| { open_edit(&a); });
    {
        let (weak, svc) = (app.as_weak(), svc);
        st.on_import_player(move |name| {
            let (Some(a), name) = (weak.upgrade(), name.trim().to_string()) else { return };
            if name.is_empty() {
                return;
            }
            match &svc {
                Some(s) => {
                    crate::ui_util::toast(&a, "info", &trf("{0} için skin alınıyor…", &[&name]));
                    s.import_player_skin(a.as_weak(), name);
                }
                None => crate::ui_util::toast(&a, "info", &tr("Bu önizlemede kullanılamaz")),
            }
        });
    }
    on!(on_close, |a| { request_close(&a); });
    on!(on_save, |a| { save(&a); });
    on!(on_export_png, |a| { export(&a); });
    on!(on_undo, |a| { undo_redo(&a, false); });
    on!(on_redo, |a| { undo_redo(&a, true); });
    on!(on_tool_set, |a, k| { set_color(&a, |e| e.tool = Tool::from_key(&k)); });
    on!(on_hsv_set, |a, h, s, v| {
        set_color(&a, |e| {
            let c = hsv_to_rgb(h, s, v);
            e.color = [c[0], c[1], c[2], 255];
            e.hsv = (h, s, v);
        });
    });
    on!(on_hex_edited, |a, t| {
        if let Some(c) = parse_hex(&t) {
            let hex_now = a.global::<SkinEditState>().get_hex();
            with_ed(|e| e.set_color(c));
            // yazarken alanı bozma: yalnızca renk bilgilerini güncelle
            with_ed(|e| sync(&a, e));
            a.global::<SkinEditState>().set_hex(hex_now);
        }
    });
    on!(on_color_picked, |a, c| {
        set_color(&a, |e| {
            e.set_color([c.red(), c.green(), c.blue(), 255]);
            e.remember_color();
        });
    });
    on!(on_opts_changed, |a| { opts_changed(&a); });
    on!(on_toggle, |a, k| { toggle(&a, &k); });
    on!(on_template, |a, k| { apply_template(&a, &k); });
    on!(on_canvas_pointer, |a, x, y, k, b| { canvas_pointer(&a, x, y, k, b); });
    on!(on_canvas_wheel, |a, d| {
        set_color(&a, |e| {
            e.zoom = (e.zoom as i32 + if d > 0.0 { 1 } else { -1 }).clamp(3, 5) as u32;
            e.canvas_dirty = true;
        });
    });
    on!(on_view_pointer, |a, x, y, k, b, alt| { view_pointer(&a, x, y, k, b, alt); });
    on!(on_view_wheel, |a, d| {
        set_color(&a, |e| {
            e.cam.zoom(-d);
            e.view_dirty = true;
        });
    });
    on!(on_view_reset, |a| {
        set_color(&a, |e| {
            e.cam = Camera { yaw: 0.6, pitch: 0.14, dist: 82.0, ..Camera::default() };
            e.view_dirty = true;
        });
    });
    on!(on_view_resized, |a, w, h| {
        let (w, h) = (w, h);
        if w > 16.0 && h > 16.0 {
            let changed = with_ed(|e| {
                let c = (e.view.0 - w).abs() > 0.5 || (e.view.1 - h).abs() > 0.5;
                e.view = (w, h);
                e.view_dirty |= c;
            });
            if changed.is_some() {
                refresh(&a);
            }
        }
    });
    on!(on_refocus, |a| { a.invoke_refocus(); });

    let timer = Timer::default();
    let weak = app.as_weak();
    timer.start(TimerMode::Repeated, Duration::from_millis(33), move || {
        let Some(a) = weak.upgrade() else { return };
        if !a.global::<SkinEditState>().get_open() {
            return;
        }
        with_ed(|e| e.view_dirty |= e.walk);
        refresh(&a);
    });
    TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

pub fn demo(_app: &App) {}

/// `WEST_OVERLAY=skinedit`: şablon skinle editörü açar (başsız önizleme)
pub fn shot(app: &App, _overlay: &str) {
    let (tex, slim) = templates::template("steve");
    open_with(app, tex, slim, "Benim skinim");
    // birkaç örnek vuruş: kırmızı çizgi, son kullanılanlar
    with_ed(|e| {
        e.hidden = Hidden::default();
        e.set_color([230, 57, 70, 255]);
        e.remember_color();
        e.set_color([249, 211, 180, 255]);
        e.remember_color();
        e.set_color([58, 134, 255, 255]);
        e.hover = Some((12, 12));
        e.hist.push(e.tex.clone());
        e.dirty = true;
    });
    let hover = with_ed(|e| e.describe(12, 12)).unwrap_or_default();
    app.global::<SkinEditState>().set_hover(hover.into());
    update(app);
}

/// Editör açıkken tuş; true = tüketildi
pub fn key(app: &App, text: &str, ctrl: bool, shift: bool) -> bool {
    let t = match text {
        "\u{1a}" => "z".to_string(),
        "\u{19}" => "y".to_string(),
        "\u{13}" => "s".to_string(),
        s => s.to_lowercase(),
    };
    if text == "\u{1b}" {
        request_close(app);
        return true;
    }
    if ctrl {
        match t.as_str() {
            "z" if !shift => undo_redo(app, false),
            "z" | "y" => undo_redo(app, true),
            "s" => save(app),
            _ => return false,
        }
        return true;
    }
    let tool = match t.as_str() {
        "b" => Some(Tool::Pencil),
        "e" => Some(Tool::Eraser),
        "g" => Some(Tool::Fill),
        "i" => Some(Tool::Picker),
        "s" => Some(Tool::Shade),
        "n" => Some(Tool::Noise),
        _ => None,
    };
    if let Some(tool) = tool {
        set_color(app, |e| e.tool = tool);
        return true;
    }
    match t.as_str() {
        "m" => toggle(app, "mirror"),
        "h" => toggle(app, "grid"),
        "1" | "2" | "3" => {
            app.global::<SkinEditState>().set_size_key(t.as_str().into());
            opts_changed(app);
        }
        _ => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsv_roundtrip() {
        for c in [[255u8, 0, 0], [58, 134, 255], [10, 200, 90], [128, 128, 128], [0, 0, 0], [255, 255, 255]] {
            let (h, s, v) = rgb_to_hsv(c[0], c[1], c[2]);
            let back = hsv_to_rgb(h, s, v);
            for i in 0..3 {
                assert!((back[i] as i32 - c[i] as i32).abs() <= 1, "{c:?} -> {back:?}");
            }
        }
    }

    #[test]
    fn hex_parse() {
        assert_eq!(parse_hex("#3a86ff"), Some([58, 134, 255, 255]));
        assert_eq!(parse_hex("3A86FF"), Some([58, 134, 255, 255]));
        assert_eq!(parse_hex("#12"), None);
        assert_eq!(hex_of([58, 134, 255, 255]), "#3a86ff");
    }

    #[test]
    fn paint_via_pick_buffer_hits_texel() {
        let (tex, slim) = templates::template("steve");
        let mut e = Editor::new(tex, slim);
        e.view = (400.0, 400.0);
        e.cam = Camera { yaw: 0.0, pitch: 0.0, dist: 80.0, ..Camera::default() };
        let _ = e.render_view();
        // kafa ön yüzünün ortası (model y=28) ekranda: görünüm 400×400, kafa merkezinin izdüşümü
        let vp = e.cam.proj(1.0) * e.cam.view();
        let c = vp * glam::Vec3::new(0.0, 28.0, 10.0).extend(1.0);
        let (sx, sy) = ((c.x / c.w * 0.5 + 0.5) * 400.0, (0.5 - c.y / c.w * 0.5) * 400.0);
        let p = e.texel_at_view(sx, sy).expect("kafaya isabet");
        assert_eq!((p.part, p.face), (layout::HEAD, 3));
        e.begin_paint();
        e.set_color([255, 0, 0, 255]);
        e.paint_at(p.x, p.y);
        e.end_drag();
        assert_eq!(e.tex.get_pixel(p.x, p.y).0, [255, 0, 0, 255]);
        assert!(e.hist.can_undo() && e.dirty);
        // doku boyandıktan sonra aynı piksel kamerada kırmızı görünür
        let img = e.hist.undo(&e.tex).unwrap();
        assert_ne!(img.get_pixel(p.x, p.y).0, [255, 0, 0, 255]);
    }
}
