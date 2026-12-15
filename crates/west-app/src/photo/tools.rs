//! Çizim araçları: fırça/silgi (kapsama tamponlu vuruş), kova, degrade, şekil, taşıma, kırpma yardımcıları.

use super::doc::{blank, IRect};
use super::select::Mask;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Stroke as SkStroke, Transform};

/// Fırçanın pikselleri nasıl değiştirdiği
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fx {
    /// düz boya (ya da silgi)
    Paint,
    /// açıkla / karart: pozlama fırçaları
    Dodge,
    Burn,
    /// bulanıklaştır / keskinleştir fırçaları
    Blur,
    Sharpen,
    /// klon damgası: kaynak = hedef - (dx, dy)
    Clone { dx: i32, dy: i32 },
    /// iyileştirme: kaynağın dokusu, hedefin rengi ve ışığıyla
    Heal { dx: i32, dy: i32 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    /// çap (px)
    pub size: f32,
    /// 0..1: 1 = sert kenar
    pub hardness: f32,
    /// 0..1
    pub opacity: f32,
    pub color: [u8; 3],
    pub erase: bool,
    pub fx: Fx,
}

/// Tek bir fırça vuruşu: yuvarlak damgalar yol boyunca kapsama tamponuna işlenir (en büyük değer kalır),
/// böylece vuruş içinde çakışma opaklığı artırmaz. `apply` tamponu orijinal katmanın üstüne uygular.
pub struct Stroke {
    pub brush: Brush,
    w: u32,
    h: u32,
    cov: Vec<u8>,
    last: Option<(f32, f32)>,
    carry: f32,
}

impl Stroke {
    pub fn new(w: u32, h: u32, brush: Brush) -> Self {
        Self { brush, w, h, cov: vec![0; (w * h) as usize], last: None, carry: 0.0 }
    }

    fn spacing(&self) -> f32 {
        (self.brush.size * 0.1).max(0.7)
    }

    fn stamp(&mut self, cx: f32, cy: f32) -> IRect {
        let r = (self.brush.size / 2.0).max(0.5);
        let inner = r * self.brush.hardness.clamp(0.0, 0.99);
        let rect = IRect::new((cx - r - 1.0).floor() as i32, (cy - r - 1.0).floor() as i32, (cx + r + 2.0).ceil() as i32, (cy + r + 2.0).ceil() as i32).clamp(self.w, self.h);
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let (dx, dy) = (x as f32 + 0.5 - cx, y as f32 + 0.5 - cy);
                let d = (dx * dx + dy * dy).sqrt();
                let edge = (r - d + 0.5).clamp(0.0, 1.0);
                if edge <= 0.0 {
                    continue;
                }
                let fall = if d <= inner { 1.0 } else { ((r - d) / (r - inner).max(1e-3)).clamp(0.0, 1.0) };
                let fall = fall * fall * (3.0 - 2.0 * fall);
                let c = (edge * fall * 255.0) as u8;
                let o = (y as u32 * self.w + x as u32) as usize;
                if c > self.cov[o] {
                    self.cov[o] = c;
                }
            }
        }
        rect
    }

    /// Yolu (x, y) noktasına uzatır; değişen bölgeyi döndürür
    pub fn stamp_to(&mut self, x: f32, y: f32) -> IRect {
        let Some((lx, ly)) = self.last else {
            self.last = Some((x, y));
            return self.stamp(x, y);
        };
        let (dx, dy) = (x - lx, y - ly);
        let len = (dx * dx + dy * dy).sqrt();
        let sp = self.spacing();
        let mut dirty = IRect::EMPTY;
        let mut t = sp - self.carry;
        while t <= len {
            let k = t / len;
            dirty = dirty.union(&self.stamp(lx + dx * k, ly + dy * k));
            t += sp;
        }
        self.carry = (len - (t - sp)).max(0.0);
        self.last = Some((x, y));
        dirty
    }

    /// `orig` üzerine vuruşu uygular ve `dst`'in `rect` bölgesine yazar
    pub fn apply(&self, orig: &Pixmap, dst: &mut Pixmap, sel: Option<&Mask>, rect: IRect) {
        let rect = rect.clamp(self.w, self.h);
        let w = self.w as usize;
        let op = self.brush.opacity.clamp(0.0, 1.0);
        let col = self.brush.color;
        if self.brush.fx != Fx::Paint {
            self.apply_fx(orig, dst, sel, rect, op);
            return;
        }
        for y in rect.y0 as usize..rect.y1 as usize {
            for x in rect.x0 as usize..rect.x1 as usize {
                let i = y * w + x;
                let mut c = self.cov[i] as f32 / 255.0 * op;
                if let Some(s) = sel {
                    c *= s.data[i] as f32 / 255.0;
                }
                let o = &orig.data()[i * 4..i * 4 + 4];
                let d = &mut dst.data_mut()[i * 4..i * 4 + 4];
                if c <= 0.0 {
                    d.copy_from_slice(o);
                    continue;
                }
                if self.brush.erase {
                    for k in 0..4 {
                        d[k] = (o[k] as f32 * (1.0 - c) + 0.5) as u8;
                    }
                } else {
                    for k in 0..3 {
                        d[k] = (o[k] as f32 * (1.0 - c) + col[k] as f32 * c + 0.5).min(255.0) as u8;
                    }
                    d[3] = (o[3] as f32 * (1.0 - c) + 255.0 * c + 0.5).min(255.0) as u8;
                }
            }
        }
    }
}

/// Ön-çarpılmış `p` üzerinde (x, y) çevresindeki (2r+1)² kutunun ortalaması
fn box_avg(p: &[u8], w: i32, h: i32, x: i32, y: i32, r: i32) -> [f32; 4] {
    let mut acc = [0f32; 4];
    let mut n = 0f32;
    for yy in (y - r).max(0)..=(y + r).min(h - 1) {
        for xx in (x - r).max(0)..=(x + r).min(w - 1) {
            let o = ((yy * w + xx) * 4) as usize;
            for k in 0..4 {
                acc[k] += p[o + k] as f32;
            }
            n += 1.0;
        }
    }
    if n > 0.0 {
        for v in &mut acc {
            *v /= n;
        }
    }
    acc
}

fn px_at(p: &[u8], w: i32, h: i32, x: i32, y: i32) -> [f32; 4] {
    if x < 0 || y < 0 || x >= w || y >= h {
        return [0.0; 4];
    }
    let o = ((y * w + x) * 4) as usize;
    [p[o] as f32, p[o + 1] as f32, p[o + 2] as f32, p[o + 3] as f32]
}

impl Stroke {
    /// Boyama dışındaki fırçalar (açıkla/karart, bulanık/keskin, klon, iyileştir)
    fn apply_fx(&self, orig: &Pixmap, dst: &mut Pixmap, sel: Option<&Mask>, rect: IRect, op: f32) {
        let (w, h) = (self.w as i32, self.h as i32);
        let od = orig.data();
        let blur_r = ((self.brush.size / 14.0).round() as i32).clamp(1, 5);
        for y in rect.y0..rect.y1 {
            for x in rect.x0..rect.x1 {
                let i = (y * w + x) as usize;
                let mut c = self.cov[i] as f32 / 255.0 * op;
                if let Some(s) = sel {
                    c *= s.data[i] as f32 / 255.0;
                }
                let o = px_at(od, w, h, x, y);
                let mut out = o;
                if c > 0.0 {
                    match self.brush.fx {
                        Fx::Dodge => {
                            let k = c * 0.45;
                            for v in out.iter_mut().take(3) {
                                *v = *v + (o[3] - *v) * k;
                            }
                        }
                        Fx::Burn => {
                            let k = c * 0.45;
                            for v in out.iter_mut().take(3) {
                                *v *= 1.0 - k;
                            }
                        }
                        Fx::Blur => {
                            let a = box_avg(od, w, h, x, y, blur_r);
                            for k in 0..4 {
                                out[k] = o[k] * (1.0 - c) + a[k] * c;
                            }
                        }
                        Fx::Sharpen => {
                            let a = box_avg(od, w, h, x, y, 1);
                            for k in 0..3 {
                                out[k] = (o[k] + (o[k] - a[k]) * c * 1.6).clamp(0.0, o[3]);
                            }
                        }
                        Fx::Clone { dx, dy } => {
                            let s = px_at(od, w, h, x - dx, y - dy);
                            for k in 0..4 {
                                out[k] = o[k] * (1.0 - c) + s[k] * c;
                            }
                        }
                        Fx::Heal { dx, dy } => {
                            let s = px_at(od, w, h, x - dx, y - dy);
                            let (sa, da) = (box_avg(od, w, h, x - dx, y - dy, 3), box_avg(od, w, h, x, y, 3));
                            let mut healed = [0f32; 4];
                            for k in 0..3 {
                                healed[k] = (da[k] + (s[k] - sa[k])).clamp(0.0, 255.0);
                            }
                            healed[3] = s[3];
                            let ha = healed[3].max(1.0);
                            for k in 0..3 {
                                healed[k] = healed[k].min(ha);
                            }
                            for k in 0..4 {
                                out[k] = o[k] * (1.0 - c) + healed[k] * c;
                            }
                        }
                        Fx::Paint => {}
                    }
                }
                let d = &mut dst.data_mut()[i * 4..i * 4 + 4];
                for k in 0..4 {
                    d[k] = (out[k] + 0.5).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    /// Fırça kapsamasını gri tonlu maskeye uygular (`value`: 255 göster, 0 gizle)
    pub fn apply_mask(&self, orig: &[u8], dst: &mut [u8], rect: IRect, value: u8) {
        let rect = rect.clamp(self.w, self.h);
        let w = self.w as usize;
        let op = self.brush.opacity.clamp(0.0, 1.0);
        for y in rect.y0 as usize..rect.y1 as usize {
            for x in rect.x0 as usize..rect.x1 as usize {
                let i = y * w + x;
                let c = self.cov[i] as f32 / 255.0 * op;
                dst[i] = (orig[i] as f32 * (1.0 - c) + value as f32 * c + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
}

/// `color` rengini maske kapsamasıyla (ve seçimle) `orig` üzerine boyar
pub fn paint_mask(orig: &Pixmap, mask: &Mask, color: [u8; 3], opacity: f32, sel: Option<&Mask>) -> Pixmap {
    let mut out = orig.clone();
    for (i, d) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let mut c = mask.data[i] as f32 / 255.0 * opacity;
        if let Some(s) = sel {
            c *= s.data[i] as f32 / 255.0;
        }
        if c <= 0.0 {
            continue;
        }
        for k in 0..3 {
            d[k] = (d[k] as f32 * (1.0 - c) + color[k] as f32 * c + 0.5).min(255.0) as u8;
        }
        d[3] = (d[3] as f32 * (1.0 - c) + 255.0 * c + 0.5).min(255.0) as u8;
    }
    out
}

/// Boya kovası: tıklanan renge benzeyen alanı doldurur
pub fn bucket(orig: &Pixmap, x: i32, y: i32, tol: u32, contiguous: bool, color: [u8; 3], opacity: f32, sel: Option<&Mask>) -> Pixmap {
    let m = Mask::flood(orig.data(), orig.width(), orig.height(), x, y, tol, contiguous);
    paint_mask(orig, &m, color, opacity, sel)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GradKind {
    Linear,
    Radial,
}

/// Degrade: `c0` başlangıçta, `c1` bitişte; `fade` doğruysa `c1` saydamlaşır
pub fn gradient(orig: &Pixmap, p0: (f32, f32), p1: (f32, f32), kind: GradKind, c0: [u8; 3], c1: [u8; 3], fade: bool, sel: Option<&Mask>) -> Pixmap {
    let mut out = orig.clone();
    let w = orig.width() as usize;
    let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
    let len2 = (dx * dx + dy * dy).max(1e-3);
    let len = len2.sqrt();
    for (i, d) in out.data_mut().chunks_exact_mut(4).enumerate() {
        let (x, y) = ((i % w) as f32 + 0.5, (i / w) as f32 + 0.5);
        let t = match kind {
            GradKind::Linear => ((x - p0.0) * dx + (y - p0.1) * dy) / len2,
            GradKind::Radial => ((x - p0.0).powi(2) + (y - p0.1).powi(2)).sqrt() / len,
        }
        .clamp(0.0, 1.0);
        let mut a = if fade { 1.0 - t } else { 1.0 };
        if let Some(s) = sel {
            a *= s.data[i] as f32 / 255.0;
        }
        if a <= 0.0 {
            continue;
        }
        for k in 0..3 {
            let c = c0[k] as f32 + (c1[k] as f32 - c0[k] as f32) * if fade { 0.0 } else { t };
            d[k] = (d[k] as f32 * (1.0 - a) + c * a + 0.5).min(255.0) as u8;
        }
        d[3] = (d[3] as f32 * (1.0 - a) + 255.0 * a + 0.5).min(255.0) as u8;
    }
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShapeKind {
    Rect,
    Ellipse,
    Line,
    Arrow,
}

/// Şekli saydam bir resme çizer (kenar yumuşatmalı)
pub fn render_shape(w: u32, h: u32, kind: ShapeKind, p0: (f32, f32), p1: (f32, f32), fill: Option<[u8; 3]>, stroke: Option<([u8; 3], f32)>) -> Pixmap {
    let mut pix = blank(w, h);
    let (x0, y0, x1, y1) = (p0.0.min(p1.0), p0.1.min(p1.1), p0.0.max(p1.0), p0.1.max(p1.1));
    let mut pb = PathBuilder::new();
    match kind {
        ShapeKind::Rect => {
            if let Some(r) = tiny_skia::Rect::from_ltrb(x0, y0, x1.max(x0 + 0.5), y1.max(y0 + 0.5)) {
                pb.push_rect(r);
            }
        }
        ShapeKind::Ellipse => {
            if let Some(r) = tiny_skia::Rect::from_ltrb(x0, y0, x1.max(x0 + 0.5), y1.max(y0 + 0.5)) {
                pb.push_oval(r);
            }
        }
        ShapeKind::Line | ShapeKind::Arrow => {
            pb.move_to(p0.0, p0.1);
            pb.line_to(p1.0, p1.1);
        }
    }
    let draw = |pix: &mut Pixmap, path: &tiny_skia::Path, c: [u8; 3], stroke_w: Option<f32>| {
        let mut paint = Paint::default();
        paint.set_color_rgba8(c[0], c[1], c[2], 255);
        paint.anti_alias = true;
        match stroke_w {
            None => pix.fill_path(path, &paint, FillRule::Winding, Transform::identity(), None),
            Some(sw) => {
                let st = SkStroke { width: sw.max(0.5), line_cap: LineCap::Round, line_join: LineJoin::Round, ..SkStroke::default() };
                pix.stroke_path(path, &paint, &st, Transform::identity(), None)
            }
        }
    };
    if let Some(path) = pb.finish() {
        if matches!(kind, ShapeKind::Rect | ShapeKind::Ellipse) {
            if let Some(c) = fill {
                draw(&mut pix, &path, c, None);
            }
        }
        if let Some((c, sw)) = stroke {
            draw(&mut pix, &path, c, Some(sw));
        }
    }
    if kind == ShapeKind::Arrow {
        let (dx, dy) = (p1.0 - p0.0, p1.1 - p0.1);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1.0 {
            let c = stroke.map(|s| s.0).or(fill).unwrap_or([255, 255, 255]);
            let sw = stroke.map(|s| s.1).unwrap_or(4.0);
            let head = (sw * 4.0).max(14.0).min(len);
            let (ux, uy) = (dx / len, dy / len);
            let (bx, by) = (p1.0 - ux * head, p1.1 - uy * head);
            let half = head * 0.5;
            let mut hb = PathBuilder::new();
            hb.move_to(p1.0, p1.1);
            hb.line_to(bx - uy * half, by + ux * half);
            hb.line_to(bx + uy * half, by - ux * half);
            hb.close();
            if let Some(path) = hb.finish() {
                draw(&mut pix, &path, c, None);
            }
        }
    }
    pix
}

/// `src` (ön-çarpılmış) resmini `orig` üzerine normal kipte bindirir; `sel` kapsamayı sınırlar
pub fn over(orig: &Pixmap, src: &Pixmap, sel: Option<&Mask>) -> Pixmap {
    let mut out = orig.clone();
    for (i, (d, s)) in out.data_mut().chunks_exact_mut(4).zip(src.data().chunks_exact(4)).enumerate() {
        if s[3] == 0 {
            continue;
        }
        let k = sel.map(|m| m.data[i] as u32).unwrap_or(255);
        if k == 0 {
            continue;
        }
        let sa = s[3] as u32 * k / 255;
        let inv = 255 - sa;
        for c in 0..4 {
            let sv = s[c] as u32 * k / 255;
            d[c] = (sv + (d[c] as u32 * inv + 127) / 255).min(255) as u8;
        }
    }
    out
}

/// Katman içeriğini (dx, dy) kaydırır; dışarı taşan kırpılır
pub fn shift(p: &Pixmap, dx: i32, dy: i32) -> Pixmap {
    let mut out = blank(p.width(), p.height());
    super::fx::over_offset(&mut out, p, dx, dy);
    out
}

/// Sürüklenen iki noktadan dikdörtgen; `aspect` (g/y) verilirse oran sabitlenir; belge sınırına kırpılır
pub fn drag_rect(a: (f32, f32), b: (f32, f32), aspect: Option<f32>, w: u32, h: u32) -> IRect {
    let (mut dx, mut dy) = (b.0 - a.0, b.1 - a.1);
    if let Some(r) = aspect.filter(|r| *r > 0.0) {
        let (ax, ay) = (dx.abs(), dy.abs());
        let (nx, ny) = if ax / r > ay { (ax, ax / r) } else { (ay * r, ay) };
        dx = nx * if dx < 0.0 { -1.0 } else { 1.0 };
        dy = ny * if dy < 0.0 { -1.0 } else { 1.0 };
    }
    let (x1, y1) = (a.0 + dx, a.1 + dy);
    let r = IRect::new(a.0.min(x1).round() as i32, a.1.min(y1).round() as i32, a.0.max(x1).round() as i32, a.1.max(y1).round() as i32);
    r.clamp(w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(w: u32, h: u32, c: [u8; 4]) -> Pixmap {
        let mut p = blank(w, h);
        for px in p.data_mut().chunks_exact_mut(4) {
            px.copy_from_slice(&c);
        }
        p
    }

    fn brush(size: f32) -> Brush {
        Brush { size, hardness: 1.0, opacity: 1.0, color: [255, 0, 0], erase: false, fx: Fx::Paint }
    }

    #[test]
    fn stroke_paints_line_and_respects_selection() {
        let orig = solid(40, 20, [0, 0, 0, 255]);
        let mut dst = orig.clone();
        let mut s = Stroke::new(40, 20, brush(6.0));
        let d = s.stamp_to(5.0, 10.0).union(&s.stamp_to(35.0, 10.0));
        s.apply(&orig, &mut dst, None, d);
        let at = |p: &Pixmap, x: usize, y: usize| p.data()[(y * 40 + x) * 4];
        assert_eq!(at(&dst, 20, 10), 255, "çizgi ortası boyanmalı");
        assert_eq!(at(&dst, 20, 2), 0);
        // seçim yalnızca sağ yarıyı içerir
        let sel = Mask::rect(40, 20, IRect::new(20, 0, 40, 20));
        let mut dst2 = orig.clone();
        s.apply(&orig, &mut dst2, Some(&sel), IRect::new(0, 0, 40, 20));
        assert_eq!(at(&dst2, 10, 10), 0);
        assert_eq!(at(&dst2, 30, 10), 255);
    }

    #[test]
    fn overlapping_stamps_do_not_accumulate_opacity() {
        let orig = solid(30, 30, [0, 0, 0, 255]);
        let mut dst = orig.clone();
        let mut b = brush(10.0);
        b.opacity = 0.5;
        let mut s = Stroke::new(30, 30, b);
        let mut d = IRect::EMPTY;
        for i in 0..40 {
            d = d.union(&s.stamp_to(10.0 + (i % 3) as f32, 15.0));
        }
        s.apply(&orig, &mut dst, None, d);
        let v = dst.data()[(15 * 30 + 11) * 4];
        assert!((v as i32 - 128).abs() <= 2, "{v}");
    }

    #[test]
    fn eraser_clears_alpha() {
        let orig = solid(20, 20, [10, 20, 30, 255]);
        let mut dst = orig.clone();
        let mut b = brush(8.0);
        b.erase = true;
        let mut s = Stroke::new(20, 20, b);
        let d = s.stamp_to(10.0, 10.0);
        s.apply(&orig, &mut dst, None, d);
        assert_eq!(dst.data()[(10 * 20 + 10) * 4 + 3], 0);
        assert_eq!(dst.data()[3], 255);
    }

    #[test]
    fn soft_brush_falls_off() {
        let mut s = Stroke::new(40, 40, Brush { hardness: 0.0, ..brush(30.0) });
        s.stamp_to(20.0, 20.0);
        let c = s.cov[20 * 40 + 20];
        let e = s.cov[20 * 40 + 32];
        assert!(c > 240 && e < c && e > 0, "{c} {e}");
    }

    #[test]
    fn bucket_fills_contiguous_region_only() {
        let mut p = solid(7, 3, [255, 255, 255, 255]);
        for y in 0..3 {
            p.data_mut()[(y * 7 + 3) * 4..(y * 7 + 3) * 4 + 4].copy_from_slice(&[0, 0, 0, 255]);
        }
        let r = bucket(&p, 0, 0, 10, true, [255, 0, 0], 1.0, None);
        assert_eq!(&r.data()[0..4], &[255, 0, 0, 255]);
        assert_eq!(&r.data()[(6) * 4..(6) * 4 + 4], &[255, 255, 255, 255]);
        assert_eq!(&r.data()[3 * 4..3 * 4 + 4], &[0, 0, 0, 255]);
    }

    #[test]
    fn gradient_endpoints() {
        let g = gradient(&solid(11, 1, [0, 0, 0, 255]), (0.0, 0.5), (11.0, 0.5), GradKind::Linear, [255, 0, 0], [0, 0, 255], false, None);
        assert!(g.data()[0] > 240 && g.data()[10 * 4 + 2] > 240);
        let f = gradient(&solid(11, 1, [0, 0, 0, 255]), (0.0, 0.5), (11.0, 0.5), GradKind::Linear, [255, 0, 0], [0, 0, 255], true, None);
        assert!(f.data()[10 * 4] < 30, "uçta saydam: alttaki siyah görünür");
    }

    #[test]
    fn shapes_and_arrow_draw() {
        let r = render_shape(40, 40, ShapeKind::Rect, (5.0, 5.0), (30.0, 25.0), Some([255, 0, 0]), None);
        assert_eq!(r.data()[(15 * 40 + 15) * 4 + 3], 255);
        assert_eq!(r.data()[(35 * 40 + 35) * 4 + 3], 0);
        let a = render_shape(60, 20, ShapeKind::Arrow, (4.0, 10.0), (55.0, 10.0), None, Some(([0, 255, 0], 3.0)));
        assert!(a.data()[(10 * 60 + 30) * 4 + 3] > 200);
        assert!(a.data()[(6 * 60 + 44) * 4 + 3] > 0, "ok başı çizgiden geniş olmalı");
    }

    #[test]
    fn shift_moves_pixels() {
        let mut p = blank(5, 5);
        p.data_mut()[0..4].copy_from_slice(&[9, 9, 9, 255]);
        let s = shift(&p, 2, 3);
        assert_eq!(s.data()[(3 * 5 + 2) * 4 + 3], 255);
        assert_eq!(s.data()[3], 0);
    }

    #[test]
    fn drag_rect_with_aspect_and_clamp() {
        let r = drag_rect((10.0, 10.0), (110.0, 40.0), None, 200, 100);
        assert_eq!((r.w(), r.h()), (100, 30));
        let sq = drag_rect((10.0, 10.0), (60.0, 20.0), Some(1.0), 200, 100);
        assert_eq!((sq.w(), sq.h()), (50, 50));
        let c = drag_rect((150.0, 50.0), (400.0, 300.0), None, 200, 100);
        assert_eq!((c.x1, c.y1), (200, 100));
        let rev = drag_rect((60.0, 60.0), (10.0, 20.0), None, 200, 100);
        assert_eq!((rev.x0, rev.y0, rev.x1, rev.y1), (10, 20, 60, 60));
    }

    #[test]
    fn fx_brushes_change_pixels_as_expected() {
        use tiny_skia::Pixmap;
        let mut src = Pixmap::new(40, 40).unwrap();
        for (i, p) in src.data_mut().chunks_exact_mut(4).enumerate() {
            let v = if (i % 40) < 20 { 60 } else { 200 };
            p.copy_from_slice(&[v, v, v, 255]);
        }
        let run = |fx: Fx| {
            let mut st = Stroke::new(40, 40, Brush { fx, ..brush(24.0) });
            let r = st.stamp_to(20.0, 20.0);
            let mut dst = src.clone();
            st.apply(&src, &mut dst, None, r.pad(2));
            dst
        };
        let at = |p: &Pixmap, x: usize, y: usize| p.data()[(y * 40 + x) * 4];
        assert!(at(&run(Fx::Dodge), 10, 20) > 60, "açıkla");
        assert!(at(&run(Fx::Burn), 30, 20) < 200, "karart");
        let b = run(Fx::Blur);
        assert!(at(&b, 19, 20) > 60 && at(&b, 20, 20) < 200, "bulanık kenar yumuşar");
        let k = run(Fx::Clone { dx: 10, dy: 0 });
        assert_eq!(at(&k, 22, 20), 60, "klon: kaynak 12,20 koyu");
    }
}
