//! Boyama araçları: kalem, silgi, kova, damlalık, gölgelendirme, doku fırçası (+ ayna)

use super::layout::{self, Hidden, Rect};
use image::{Rgba, RgbaImage};
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Pencil,
    Eraser,
    Fill,
    Picker,
    Shade,
    Noise,
}

impl Tool {
    pub fn key(self) -> &'static str {
        match self {
            Tool::Pencil => "pencil",
            Tool::Eraser => "eraser",
            Tool::Fill => "fill",
            Tool::Picker => "picker",
            Tool::Shade => "shade",
            Tool::Noise => "noise",
        }
    }
    pub fn from_key(k: &str) -> Tool {
        match k {
            "eraser" => Tool::Eraser,
            "fill" => Tool::Fill,
            "picker" => Tool::Picker,
            "shade" => Tool::Shade,
            "noise" => Tool::Noise,
            _ => Tool::Pencil,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Brush {
    pub size: u32,
    pub color: [u8; 4],
    /// gölgelendirme: koyulaştır (true) / aydınlat
    pub dark: bool,
    /// doku fırçası genliği
    pub noise: i32,
}

/// Vuruş boyunca aynı pikselin birden çok kez gölgelenmesini önler
#[derive(Default)]
pub struct Stroke {
    pub seen: HashSet<(u32, u32)>,
    pub rng: u32,
}

impl Stroke {
    pub fn new(seed: u32) -> Self {
        Self { seen: HashSet::new(), rng: seed | 1 }
    }
    fn rand(&mut self) -> u32 {
        // xorshift32
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x
    }
}

fn set(tex: &mut RgbaImage, x: u32, y: u32, c: [u8; 4]) -> bool {
    let p = tex.get_pixel_mut(x, y);
    if p.0 == c {
        return false;
    }
    p.0 = c;
    true
}

/// Fırça bloğundaki pikseller: aynı yüz dikdörtgeni içinde kalır ve düzenlenebilir olmalı
fn block(slim: bool, hidden: &Hidden, x: u32, y: u32, size: u32) -> Vec<(u32, u32)> {
    let Some((_, _, r)) = layout::locate(slim, x, y) else { return Vec::new() };
    if !layout::editable(slim, x, y, hidden) {
        return Vec::new();
    }
    let o = (size.max(1) - 1) / 2;
    let mut out = Vec::new();
    for dy in 0..size {
        for dx in 0..size {
            let (tx, ty) = ((x + dx) as i32 - o as i32, (y + dy) as i32 - o as i32);
            if tx < 0 || ty < 0 {
                continue;
            }
            let (tx, ty) = (tx as u32, ty as u32);
            if r.contains(tx, ty) {
                out.push((tx, ty));
            }
        }
    }
    out
}

fn flood(tex: &mut RgbaImage, r: Rect, sx: u32, sy: u32, new: [u8; 4]) -> bool {
    let target = tex.get_pixel(sx, sy).0;
    if target == new {
        return false;
    }
    let mut stack = vec![(sx, sy)];
    while let Some((x, y)) = stack.pop() {
        if !r.contains(x, y) || tex.get_pixel(x, y).0 != target {
            continue;
        }
        tex.put_pixel(x, y, Rgba(new));
        if x > 0 {
            stack.push((x - 1, y));
        }
        if y > 0 {
            stack.push((x, y - 1));
        }
        stack.push((x + 1, y));
        stack.push((x, y + 1));
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn apply_one(tex: &mut RgbaImage, slim: bool, hidden: &Hidden, tool: Tool, br: &Brush, x: u32, y: u32, stroke: &mut Stroke) -> bool {
    if x >= 64 || y >= 64 {
        return false;
    }
    let mut changed = false;
    match tool {
        Tool::Picker => {}
        Tool::Fill => {
            if let Some((_, _, r)) = layout::locate(slim, x, y) {
                if layout::editable(slim, x, y, hidden) {
                    changed = flood(tex, r, x, y, br.color);
                }
            }
        }
        Tool::Pencil => {
            for (tx, ty) in block(slim, hidden, x, y, br.size) {
                changed |= set(tex, tx, ty, br.color);
            }
        }
        Tool::Eraser => {
            for (tx, ty) in block(slim, hidden, x, y, br.size) {
                changed |= set(tex, tx, ty, [0, 0, 0, 0]);
            }
        }
        Tool::Shade => {
            for (tx, ty) in block(slim, hidden, x, y, br.size) {
                let p = tex.get_pixel(tx, ty).0;
                if p[3] == 0 || !stroke.seen.insert((tx, ty)) {
                    continue;
                }
                let f = |c: u8| -> u8 {
                    if br.dark {
                        (c as f32 * 0.84) as u8
                    } else {
                        (c as f32 + (255.0 - c as f32) * 0.18) as u8
                    }
                };
                changed |= set(tex, tx, ty, [f(p[0]), f(p[1]), f(p[2]), p[3]]);
            }
        }
        Tool::Noise => {
            for (tx, ty) in block(slim, hidden, x, y, br.size) {
                let p = tex.get_pixel(tx, ty).0;
                if p[3] == 0 || !stroke.seen.insert((tx, ty)) {
                    continue;
                }
                let amp = br.noise.max(1);
                let d = (stroke.rand() % (2 * amp as u32 + 1)) as i32 - amp;
                let f = |c: u8| (c as i32 + d).clamp(0, 255) as u8;
                changed |= set(tex, tx, ty, [f(p[0]), f(p[1]), f(p[2]), p[3]]);
            }
        }
    }
    changed
}

/// Aracı (x,y) pikseline uygular; `mirror` açıksa karşı tarafa da. Doku değiştiyse true
#[allow(clippy::too_many_arguments)]
pub fn apply(tex: &mut RgbaImage, slim: bool, hidden: &Hidden, tool: Tool, br: &Brush, x: u32, y: u32, mirror: bool, stroke: &mut Stroke) -> bool {
    let mut changed = apply_one(tex, slim, hidden, tool, br, x, y, stroke);
    if mirror && tool != Tool::Picker {
        if let Some((mx, my)) = layout::mirror(slim, x, y) {
            if (mx, my) != (x, y) {
                changed |= apply_one(tex, slim, hidden, tool, br, mx, my, stroke);
            }
        }
    }
    changed
}

/// Damlalık: saydam olmayan pikselin rengi
pub fn pick(tex: &RgbaImage, x: u32, y: u32) -> Option<[u8; 4]> {
    if x >= 64 || y >= 64 {
        return None;
    }
    let p = tex.get_pixel(x, y).0;
    (p[3] > 0).then_some([p[0], p[1], p[2], 255])
}

/// İki piksel arası düz çizgi (Bresenham), uçlar dahil
pub fn line(a: (u32, u32), b: (u32, u32)) -> Vec<(u32, u32)> {
    let (mut x0, mut y0, x1, y1) = (a.0 as i32, a.1 as i32, b.0 as i32, b.1 as i32);
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let mut err = dx + dy;
    let mut out = Vec::new();
    loop {
        out.push((x0 as u32, y0 as u32));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x0 += sx;
        }
        if e2 <= dx {
            err += dx;
            y0 += sy;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brush(c: [u8; 4]) -> Brush {
        Brush { size: 1, color: c, dark: true, noise: 10 }
    }

    #[test]
    fn pencil_paints_and_stays_in_face() {
        let mut t = RgbaImage::new(64, 64);
        let mut s = Stroke::new(1);
        let mut b = brush([255, 0, 0, 255]);
        assert!(apply(&mut t, false, &Hidden::default(), Tool::Pencil, &b, 10, 10, false, &mut s));
        assert_eq!(t.get_pixel(10, 10).0, [255, 0, 0, 255]);
        // baş ön yüzünün (8..16, 8..16) sol kenarında 3×3 fırça yüz dışına taşmaz
        b.size = 3;
        apply(&mut t, false, &Hidden::default(), Tool::Pencil, &b, 8, 8, false, &mut s);
        assert_eq!(t.get_pixel(7, 8).0, [0, 0, 0, 0], "komşu yüze taşmamalı");
    }

    #[test]
    fn mirror_paints_other_arm() {
        let mut t = RgbaImage::new(64, 64);
        let mut s = Stroke::new(1);
        // sağ kol ön yüzü (44,20) ↔ sol kol ön yüzü (36,52)... (aynalı karşılık)
        let (mx, my) = layout::mirror(false, 44, 20).unwrap();
        apply(&mut t, false, &Hidden::default(), Tool::Pencil, &brush([1, 2, 3, 255]), 44, 20, true, &mut s);
        assert_eq!(t.get_pixel(mx, my).0, [1, 2, 3, 255]);
    }

    #[test]
    fn eraser_and_hidden() {
        let mut t = RgbaImage::from_pixel(64, 64, Rgba([9, 9, 9, 255]));
        let mut s = Stroke::new(1);
        let mut h = Hidden::default();
        h.parts[layout::HEAD as usize] = true;
        assert!(!apply(&mut t, false, &h, Tool::Eraser, &brush([0; 4]), 10, 10, false, &mut s));
        assert!(apply(&mut t, false, &Hidden::default(), Tool::Eraser, &brush([0; 4]), 10, 10, false, &mut s));
        assert_eq!(t.get_pixel(10, 10)[3], 0);
    }

    #[test]
    fn fill_is_limited_to_face() {
        let mut t = RgbaImage::from_pixel(64, 64, Rgba([5, 5, 5, 255]));
        let mut s = Stroke::new(1);
        assert!(apply(&mut t, false, &Hidden::default(), Tool::Fill, &brush([200, 0, 0, 255]), 10, 10, false, &mut s));
        assert_eq!(t.get_pixel(8, 8).0, [200, 0, 0, 255]);
        assert_eq!(t.get_pixel(15, 15).0, [200, 0, 0, 255]);
        assert_eq!(t.get_pixel(16, 8).0, [5, 5, 5, 255], "başka yüze taşmamalı");
        assert_eq!(t.get_pixel(7, 8).0, [5, 5, 5, 255]);
    }

    #[test]
    fn shade_once_per_stroke() {
        let mut t = RgbaImage::from_pixel(64, 64, Rgba([100, 100, 100, 255]));
        let mut s = Stroke::new(1);
        let b = brush([0; 4]);
        apply(&mut t, false, &Hidden::default(), Tool::Shade, &b, 10, 10, false, &mut s);
        let once = t.get_pixel(10, 10)[0];
        apply(&mut t, false, &Hidden::default(), Tool::Shade, &b, 10, 10, false, &mut s);
        assert_eq!(t.get_pixel(10, 10)[0], once);
        assert!(once < 100);
    }

    #[test]
    fn bresenham_endpoints() {
        let l = line((1, 1), (5, 3));
        assert_eq!(l.first(), Some(&(1, 1)));
        assert_eq!(l.last(), Some(&(5, 3)));
    }
}
