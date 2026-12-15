//! WestPhoto belgesi: katmanlar, karışım kipleri ve birleştirme (composite).
//! Katman pikselleri `Arc<Pixmap>` (ön-çarpılmış RGBA8) olarak tutulur: geçmiş adımları değişmeyen katmanları paylaşır,
//! bir katman değişecekse `Arc::make_mut` ile yalnızca o katman kopyalanır.

use super::select::Mask;
use super::text::TextData;
use std::sync::Arc;
use tiny_skia::Pixmap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blend {
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    Add,
}

impl Blend {
    pub const ALL: [Blend; 17] = [
        Blend::Normal,
        Blend::Multiply,
        Blend::Screen,
        Blend::Overlay,
        Blend::Darken,
        Blend::Lighten,
        Blend::ColorDodge,
        Blend::ColorBurn,
        Blend::HardLight,
        Blend::SoftLight,
        Blend::Difference,
        Blend::Exclusion,
        Blend::Hue,
        Blend::Saturation,
        Blend::Color,
        Blend::Luminosity,
        Blend::Add,
    ];

    /// Türkçe ad (çeviri anahtarı)
    pub fn label(self) -> &'static str {
        match self {
            Blend::Normal => "Normal",
            Blend::Multiply => "Çarp",
            Blend::Screen => "Ekran",
            Blend::Overlay => "Bindirme",
            Blend::Darken => "Koyulaştır",
            Blend::Lighten => "Açıklaştır",
            Blend::ColorDodge => "Renk soldurma",
            Blend::ColorBurn => "Renk yakma",
            Blend::HardLight => "Sert ışık",
            Blend::SoftLight => "Yumuşak ışık",
            Blend::Difference => "Fark",
            Blend::Exclusion => "Dışlama",
            Blend::Hue => "Ton",
            Blend::Saturation => "Doygunluk",
            Blend::Color => "Renk",
            Blend::Luminosity => "Parlaklık",
            Blend::Add => "Doğrusal ekle",
        }
    }

    pub fn index(self) -> usize {
        Blend::ALL.iter().position(|b| *b == self).unwrap_or(0)
    }

    pub fn step(self, d: i32) -> Blend {
        let n = Blend::ALL.len() as i32;
        Blend::ALL[((self.index() as i32 + d).rem_euclid(n)) as usize]
    }
}

type Rgb = [f32; 3];

fn lum(c: Rgb) -> f32 {
    0.3 * c[0] + 0.59 * c[1] + 0.11 * c[2]
}

fn clip_color(c: Rgb) -> Rgb {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut c = c;
    if n < 0.0 {
        for v in &mut c {
            *v = l + (*v - l) * l / (l - n);
        }
    }
    if x > 1.0 {
        for v in &mut c {
            *v = l + (*v - l) * (1.0 - l) / (x - l);
        }
    }
    c
}

fn set_lum(c: Rgb, l: f32) -> Rgb {
    let d = l - lum(c);
    clip_color([c[0] + d, c[1] + d, c[2] + d])
}

fn sat(c: Rgb) -> f32 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: Rgb, s: f32) -> Rgb {
    let mut idx = [0usize, 1, 2];
    idx.sort_by(|a, b| c[*a].partial_cmp(&c[*b]).unwrap_or(std::cmp::Ordering::Equal));
    let (mn, md, mx) = (idx[0], idx[1], idx[2]);
    let mut out = [0.0; 3];
    if c[mx] > c[mn] {
        out[md] = (c[md] - c[mn]) * s / (c[mx] - c[mn]);
        out[mx] = s;
    }
    out
}

fn sep(mode: Blend, cb: f32, cs: f32) -> f32 {
    match mode {
        Blend::Multiply => cb * cs,
        Blend::Screen => cb + cs - cb * cs,
        Blend::Overlay => sep(Blend::HardLight, cs, cb),
        Blend::Darken => cb.min(cs),
        Blend::Lighten => cb.max(cs),
        Blend::ColorDodge => {
            if cb == 0.0 {
                0.0
            } else if cs >= 1.0 {
                1.0
            } else {
                (cb / (1.0 - cs)).min(1.0)
            }
        }
        Blend::ColorBurn => {
            if cb >= 1.0 {
                1.0
            } else if cs <= 0.0 {
                0.0
            } else {
                1.0 - ((1.0 - cb) / cs).min(1.0)
            }
        }
        Blend::HardLight => {
            if cs <= 0.5 {
                cb * 2.0 * cs
            } else {
                let s2 = 2.0 * cs - 1.0;
                cb + s2 - cb * s2
            }
        }
        Blend::SoftLight => {
            if cs <= 0.5 {
                cb - (1.0 - 2.0 * cs) * cb * (1.0 - cb)
            } else {
                let d = if cb <= 0.25 { ((16.0 * cb - 12.0) * cb + 4.0) * cb } else { cb.sqrt() };
                cb + (2.0 * cs - 1.0) * (d - cb)
            }
        }
        Blend::Difference => (cb - cs).abs(),
        Blend::Exclusion => cb + cs - 2.0 * cb * cs,
        Blend::Add => (cb + cs).min(1.0),
        _ => cs,
    }
}

/// W3C birleştirme formülündeki B(cb, cs): düz (ön-çarpılmamış) renkler, 0..1
pub fn blend_px(mode: Blend, cb: Rgb, cs: Rgb) -> Rgb {
    match mode {
        Blend::Normal => cs,
        Blend::Hue => set_lum(set_sat(cs, sat(cb)), lum(cb)),
        Blend::Saturation => set_lum(set_sat(cb, sat(cs)), lum(cb)),
        Blend::Color => set_lum(cs, lum(cb)),
        Blend::Luminosity => set_lum(cb, lum(cs)),
        m => [sep(m, cb[0], cs[0]), sep(m, cb[1], cs[1]), sep(m, cb[2], cs[2])],
    }
}

// ───────────────────────── geometri ─────────────────────────

/// Yarı açık dikdörtgen [x0,x1) × [y0,y1)
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IRect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl IRect {
    pub const EMPTY: IRect = IRect { x0: 0, y0: 0, x1: 0, y1: 0 };
    pub fn new(x0: i32, y0: i32, x1: i32, y1: i32) -> Self {
        Self { x0, y0, x1, y1 }
    }
    pub fn is_empty(&self) -> bool {
        self.x1 <= self.x0 || self.y1 <= self.y0
    }
    pub fn w(&self) -> i32 {
        (self.x1 - self.x0).max(0)
    }
    pub fn h(&self) -> i32 {
        (self.y1 - self.y0).max(0)
    }
    pub fn union(&self, o: &IRect) -> IRect {
        if self.is_empty() {
            return *o;
        }
        if o.is_empty() {
            return *self;
        }
        IRect::new(self.x0.min(o.x0), self.y0.min(o.y0), self.x1.max(o.x1), self.y1.max(o.y1))
    }
    pub fn clamp(&self, w: u32, h: u32) -> IRect {
        IRect::new(self.x0.max(0), self.y0.max(0), self.x1.min(w as i32), self.y1.min(h as i32))
    }
    pub fn pad(&self, p: i32) -> IRect {
        IRect::new(self.x0 - p, self.y0 - p, self.x1 + p, self.y1 + p)
    }
}

// ───────────────────────── belge ─────────────────────────

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f32,
    pub dy: f32,
    pub blur: f32,
    pub color: [u8; 3],
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glow {
    pub blur: f32,
    pub color: [u8; 3],
    pub opacity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outline {
    pub width: f32,
    pub color: [u8; 3],
}

/// Katman efektleri (`core.ts` drawFx): gölge, parıltı, dış çizgi
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Effects {
    pub shadow: Option<Shadow>,
    pub glow: Option<Glow>,
    pub stroke: Option<Outline>,
}

impl Effects {
    pub fn any(&self) -> bool {
        self.shadow.is_some() || self.glow.is_some() || self.stroke.is_some()
    }
}

#[derive(Clone)]
pub struct Layer {
    pub id: u32,
    pub name: String,
    pub pix: Arc<Pixmap>,
    pub visible: bool,
    pub opacity: f32,
    pub blend: Blend,
    pub text: Option<TextData>,
    pub fx: Effects,
    /// katman maskesi: 255 görünür, 0 gizli
    pub mask: Option<Arc<super::select::Mask>>,
}

#[derive(Clone)]
pub struct Doc {
    pub w: u32,
    pub h: u32,
    /// alttan üste
    pub layers: Vec<Layer>,
    pub active: usize,
    pub sel: Option<Arc<Mask>>,
    pub next_id: u32,
}

pub fn blank(w: u32, h: u32) -> Pixmap {
    Pixmap::new(w.max(1), h.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).expect("1x1 pixmap"))
}

impl Doc {
    /// Tek "Arka plan" katmanlı belge
    pub fn from_pixmap(p: Pixmap, name: &str) -> Doc {
        let (w, h) = (p.width(), p.height());
        let layer = Layer { id: 1, name: name.to_string(), pix: Arc::new(p), visible: true, opacity: 1.0, blend: Blend::Normal, text: None, fx: Effects::default(), mask: None };
        Doc { w, h, layers: vec![layer], active: 0, sel: None, next_id: 2 }
    }

    pub fn from_rgba(w: u32, h: u32, straight: &[u8], name: &str) -> Doc {
        let mut p = blank(w, h);
        for (d, s) in p.data_mut().chunks_exact_mut(4).zip(straight.chunks_exact(4)) {
            let a = s[3] as u32;
            d[0] = ((s[0] as u32 * a + 127) / 255) as u8;
            d[1] = ((s[1] as u32 * a + 127) / 255) as u8;
            d[2] = ((s[2] as u32 * a + 127) / 255) as u8;
            d[3] = s[3];
        }
        Doc::from_pixmap(p, name)
    }

    pub fn active_layer(&self) -> &Layer {
        &self.layers[self.active.min(self.layers.len() - 1)]
    }

    pub fn new_layer(&mut self, name: &str) -> usize {
        let l = Layer { id: self.next_id, name: name.to_string(), pix: Arc::new(blank(self.w, self.h)), visible: true, opacity: 1.0, blend: Blend::Normal, text: None, fx: Effects::default(), mask: None };
        self.next_id += 1;
        let at = (self.active + 1).min(self.layers.len());
        self.layers.insert(at, l);
        self.active = at;
        at
    }

    pub fn duplicate_layer(&mut self) {
        let mut l = self.active_layer().clone();
        l.id = self.next_id;
        self.next_id += 1;
        l.name = format!("{} +", l.name);
        let at = self.active + 1;
        self.layers.insert(at, l);
        self.active = at;
    }

    /// Son katman silinemez
    pub fn delete_layer(&mut self) -> bool {
        if self.layers.len() <= 1 {
            return false;
        }
        self.layers.remove(self.active);
        self.active = self.active.min(self.layers.len() - 1);
        true
    }

    pub fn move_layer(&mut self, d: i32) -> bool {
        let to = self.active as i32 + d;
        if to < 0 || to >= self.layers.len() as i32 {
            return false;
        }
        self.layers.swap(self.active, to as usize);
        self.active = to as usize;
        true
    }

    /// Etkin katmanı altındakiyle birleştirir (altındakinin adı/kipi kalır)
    pub fn merge_down(&mut self) -> bool {
        if self.active == 0 {
            return false;
        }
        let top = self.layers.remove(self.active);
        self.active -= 1;
        let (w, h) = (self.w, self.h);
        let below = &mut self.layers[self.active];
        let mut tmp = Doc { w, h, layers: vec![below.clone(), top], active: 0, sel: None, next_id: 0 };
        tmp.layers[0].opacity = 1.0;
        tmp.layers[0].blend = Blend::Normal;
        tmp.layers[0].fx = Effects::default();
        tmp.layers[0].visible = true;
        tmp.layers[1].visible = true;
        let flat = tmp.flatten();
        below.pix = Arc::new(flat);
        below.text = None;
        below.mask = None;
        true
    }

    /// Tüm görünür katmanları tek bir resme indirger
    pub fn flatten(&self) -> Pixmap {
        let mut out = blank(self.w, self.h);
        composite(self, out.data_mut(), IRect::new(0, 0, self.w as i32, self.h as i32), None);
        out
    }

    /// Düz (ön-çarpılmamış) RGBA baytları
    pub fn flatten_straight(&self) -> Vec<u8> {
        let p = self.flatten();
        unpremultiply(p.data())
    }

    /// Tüm katmanları dikdörtgene kırpar (seçim silinir)
    pub fn crop(&mut self, r: IRect) -> bool {
        let r = r.clamp(self.w, self.h);
        if r.is_empty() {
            return false;
        }
        for l in &mut self.layers {
            l.pix = Arc::new(crop_pixmap(&l.pix, r));
            if let Some(m) = &l.mask {
                let mut nm = super::select::Mask::rect(r.w() as u32, r.h() as u32, IRect::new(0, 0, r.w(), r.h()));
                for y in 0..r.h() as usize {
                    for x in 0..r.w() as usize {
                        nm.data[y * r.w() as usize + x] = m.data[(y + r.y0 as usize) * m.w as usize + x + r.x0 as usize];
                    }
                }
                l.mask = Some(Arc::new(nm));
            }
            if let Some(t) = &mut l.text {
                t.x -= r.x0 as f32;
                t.y -= r.y0 as f32;
            }
        }
        self.w = r.w() as u32;
        self.h = r.h() as u32;
        self.sel = None;
        true
    }
}

pub fn flatten_pix(d: &Doc) -> Pixmap {
    d.flatten()
}

pub fn crop_pixmap(p: &Pixmap, r: IRect) -> Pixmap {
    let r = r.clamp(p.width(), p.height());
    let mut out = blank(r.w() as u32, r.h() as u32);
    let (sw, ow) = (p.width() as usize * 4, out.width() as usize * 4);
    for y in 0..r.h() as usize {
        let s = (y + r.y0 as usize) * sw + r.x0 as usize * 4;
        out.data_mut()[y * ow..y * ow + ow].copy_from_slice(&p.data()[s..s + ow]);
    }
    out
}

pub fn unpremultiply(d: &[u8]) -> Vec<u8> {
    let mut o = d.to_vec();
    for px in o.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    o
}

// ───────────────────────── birleştirme ─────────────────────────

struct Src<'a> {
    data: &'a [u8],
    op: f32,
    blend: Blend,
}

fn composite_row(y: usize, row: &mut [u8], x0: usize, x1: usize, w: usize, srcs: &[Src]) {
    for v in &mut row[x0 * 4..x1 * 4] {
        *v = 0;
    }
    for s in srcs {
        let base = y * w * 4;
        for x in x0..x1 {
            let sp = &s.data[base + x * 4..base + x * 4 + 4];
            if sp[3] == 0 {
                continue;
            }
            let d = &mut row[x * 4..x * 4 + 4];
            if s.blend == Blend::Normal {
                let k = (s.op * 256.0) as u32;
                let sa = (sp[3] as u32 * k) >> 8;
                let inv = 255 - sa;
                for c in 0..4 {
                    let sv = (sp[c] as u32 * k) >> 8;
                    d[c] = (sv + (d[c] as u32 * inv + 127) / 255).min(255) as u8;
                }
                continue;
            }
            let sa_raw = sp[3] as f32 / 255.0;
            let sa = sa_raw * s.op;
            let cs = [sp[0] as f32 / 255.0 / sa_raw, sp[1] as f32 / 255.0 / sa_raw, sp[2] as f32 / 255.0 / sa_raw];
            let ab = d[3] as f32 / 255.0;
            let cb = if ab > 0.0 { [d[0] as f32 / 255.0 / ab, d[1] as f32 / 255.0 / ab, d[2] as f32 / 255.0 / ab] } else { [0.0; 3] };
            let b = blend_px(s.blend, cb, cs);
            for c in 0..3 {
                let co = (1.0 - sa) * (d[c] as f32 / 255.0) + (1.0 - ab) * sa * cs[c] + sa * ab * b[c];
                d[c] = (co * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
            }
            d[3] = ((sa + ab * (1.0 - sa)) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
    }
}

/// Belgeyi `out` (tam boyutlu, ön-çarpılmış RGBA) içine, yalnızca `r` bölgesine birleştirir.
/// `ovr`: (katman sırası, önizleme resmi): o katmanın yerine geçer.
pub fn composite(doc: &Doc, out: &mut [u8], r: IRect, ovr: Option<(usize, &Pixmap)>) {
    let r = r.clamp(doc.w, doc.h);
    if r.is_empty() {
        return;
    }
    let w = doc.w as usize;
    // efektli katmanlar için geçici resimler
    let mut owned: Vec<Option<Pixmap>> = Vec::with_capacity(doc.layers.len());
    for (i, l) in doc.layers.iter().enumerate() {
        let src: &Pixmap = match ovr {
            Some((oi, p)) if oi == i => p,
            _ => &l.pix,
        };
        let fxed = if l.visible && l.fx.any() { Some(super::fx::with_effects(src, &l.fx)) } else { None };
        // katman maskesi: ön-çarpılmış pikselin dört kanalı da maskeyle ölçeklenir
        owned.push(match (&l.mask, l.visible) {
            (Some(m), true) => {
                let mut p = fxed.unwrap_or_else(|| src.clone());
                for (px, &mv) in p.data_mut().chunks_exact_mut(4).zip(m.data.iter()) {
                    if mv != 255 {
                        for c in px.iter_mut() {
                            *c = ((*c as u32 * mv as u32 + 127) / 255) as u8;
                        }
                    }
                }
                Some(p)
            }
            _ => fxed,
        });
    }
    let mut srcs: Vec<Src> = Vec::new();
    for (i, l) in doc.layers.iter().enumerate() {
        if !l.visible || l.opacity <= 0.0 {
            continue;
        }
        let data: &[u8] = match (&owned[i], ovr) {
            (Some(p), _) => p.data(),
            (None, Some((oi, p))) if oi == i => p.data(),
            _ => l.pix.data(),
        };
        srcs.push(Src { data, op: l.opacity.clamp(0.0, 1.0), blend: l.blend });
    }
    let (y0, y1, x0, x1) = (r.y0 as usize, r.y1 as usize, r.x0 as usize, r.x1 as usize);
    let mut rows: Vec<(usize, &mut [u8])> = out.chunks_mut(w * 4).enumerate().skip(y0).take(y1 - y0).collect();
    let area = (x1 - x0) * (y1 - y0);
    let threads = if area < 120_000 { 1 } else { std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2).min(8) };
    let per = rows.len().div_ceil(threads).max(1);
    let srcs = &srcs;
    std::thread::scope(|sc| {
        for chunk in rows.chunks_mut(per) {
            sc.spawn(move || {
                for (y, row) in chunk.iter_mut() {
                    composite_row(*y, row, x0, x1, w, srcs);
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn px(c: [u8; 4]) -> Pixmap {
        let mut p = blank(1, 1);
        p.data_mut().copy_from_slice(&c);
        p
    }

    fn two(back: [u8; 4], front: [u8; 4], mode: Blend, op: f32) -> [u8; 4] {
        let mut d = Doc::from_pixmap(px(back), "a");
        d.layers.push(Layer { id: 9, name: "b".into(), pix: Arc::new(px(front)), visible: true, opacity: op, blend: mode, text: None, fx: Effects::default(), mask: None });
        let p = d.flatten();
        let s = p.data();
        [s[0], s[1], s[2], s[3]]
    }

    #[test]
    fn normal_opaque_replaces() {
        assert_eq!(two([10, 20, 30, 255], [200, 100, 50, 255], Blend::Normal, 1.0), [200, 100, 50, 255]);
    }

    #[test]
    fn normal_half_opacity_mixes() {
        let r = two([0, 0, 0, 255], [255, 255, 255, 255], Blend::Normal, 0.5);
        assert!((r[0] as i32 - 127).abs() <= 2 && r[3] == 255, "{r:?}");
    }

    #[test]
    fn multiply_matches_formula() {
        // 200*100/255 = 78, 255*50/255 = 50
        let r = two([200, 255, 255, 255], [100, 50, 255, 255], Blend::Multiply, 1.0);
        assert!((r[0] as i32 - 78).abs() <= 1 && (r[1] as i32 - 50).abs() <= 1 && r[2] == 255, "{r:?}");
    }

    #[test]
    fn screen_difference_and_darken() {
        let s = two([100, 100, 100, 255], [100, 100, 100, 255], Blend::Screen, 1.0);
        // 1-(1-.392)^2 = .63 -> 161
        assert!((s[0] as i32 - 161).abs() <= 2, "{s:?}");
        let d = two([200, 50, 0, 255], [50, 200, 0, 255], Blend::Difference, 1.0);
        assert_eq!([d[0], d[1], d[2]], [150, 150, 0]);
        let k = two([200, 50, 90, 255], [50, 200, 90, 255], Blend::Darken, 1.0);
        assert_eq!([k[0], k[1], k[2]], [50, 50, 90]);
    }

    #[test]
    fn over_transparent_backdrop_keeps_source() {
        // arkada hiçbir şey yokken kip etkisizdir
        let r = two([0, 0, 0, 0], [80, 40, 20, 255], Blend::Multiply, 1.0);
        assert_eq!(r, [80, 40, 20, 255]);
    }

    #[test]
    fn non_separable_luminosity_keeps_hue_of_backdrop() {
        let (cb, cs) = ([0.8, 0.2, 0.2], [0.5, 0.5, 0.5]);
        let r = blend_px(Blend::Luminosity, cb, cs);
        assert!((lum(r) - lum(cs)).abs() < 1e-3);
        assert!(r[0] > r[1]);
    }

    #[test]
    fn layer_ops() {
        let mut d = Doc::from_pixmap(blank(4, 4), "bg");
        d.new_layer("a");
        d.new_layer("b");
        assert_eq!(d.layers.len(), 3);
        assert!(d.merge_down());
        assert_eq!(d.layers.len(), 2);
        d.duplicate_layer();
        assert_eq!(d.layers.len(), 3);
        assert!(d.delete_layer() && d.delete_layer() && !d.delete_layer());
    }

    #[test]
    fn crop_all_layers() {
        let mut d = Doc::from_pixmap(blank(10, 8), "bg");
        d.new_layer("x");
        assert!(d.crop(IRect::new(2, 1, 7, 5)));
        assert_eq!((d.w, d.h), (5, 4));
        assert!(d.layers.iter().all(|l| l.pix.width() == 5 && l.pix.height() == 4));
        assert!(!d.crop(IRect::new(3, 3, 3, 9)));
    }

    #[test]
    fn crop_keeps_pixels() {
        let mut p = blank(4, 4);
        let o = (2 * 4 + 1) * 4;
        p.data_mut()[o..o + 4].copy_from_slice(&[9, 8, 7, 255]);
        let c = crop_pixmap(&p, IRect::new(1, 2, 3, 4));
        assert_eq!(&c.data()[0..4], &[9, 8, 7, 255]);
    }

    #[test]
    fn layer_mask_hides_pixels() {
        let mut d = Doc::from_pixmap(blank(4, 1), "bg");
        for px in Arc::make_mut(&mut d.layers[0].pix).data_mut().chunks_exact_mut(4) {
            px.copy_from_slice(&[255, 0, 0, 255]);
        }
        let mut m = super::super::select::Mask::rect(4, 1, IRect::new(0, 0, 4, 1));
        m.data[0] = 0;
        m.data[1] = 128;
        d.layers[0].mask = Some(Arc::new(m));
        let f = d.flatten();
        assert_eq!(f.data()[3], 0);
        assert!(f.data()[7] > 100 && f.data()[7] < 160);
        assert_eq!(f.data()[11], 255);
    }
}
