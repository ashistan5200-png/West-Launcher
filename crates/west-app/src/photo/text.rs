//! Metin katmanı: `ab_glyph` ile paketlenmiş Plus Jakarta Sans / Bricolage Grotesque yazı tipleriyle çizim.

use super::doc::{blank, IRect};
use ab_glyph::{point, Font, FontRef, PxScale, ScaleFont};
use tiny_skia::Pixmap;

static JAKARTA_REG: &[u8] = include_bytes!("../../ui/fonts/plus-jakarta-sans-400.ttf");
static JAKARTA_BOLD: &[u8] = include_bytes!("../../ui/fonts/plus-jakarta-sans-800.ttf");
static BRICOLAGE: &[u8] = include_bytes!("../../ui/fonts/bricolage-grotesque-700.ttf");
static BRICOLAGE_BOLD: &[u8] = include_bytes!("../../ui/fonts/bricolage-grotesque-800.ttf");

#[derive(Clone, Debug, PartialEq)]
pub struct TextData {
    pub text: String,
    /// 0 = Plus Jakarta Sans, 1 = Bricolage Grotesque
    pub font: u8,
    pub size: f32,
    pub color: [u8; 3],
    pub bold: bool,
    /// eğik: glifler satır yüksekliğine göre yana yatırılır
    pub italic: bool,
    /// 0 sol, 1 orta, 2 sağ
    pub align: u8,
    pub x: f32,
    pub y: f32,
    pub line_height: f32,
}

impl TextData {
    pub fn new(x: f32, y: f32, color: [u8; 3]) -> Self {
        Self { text: "West".into(), font: 0, size: 64.0, color, bold: true, italic: false, align: 0, x, y, line_height: 1.2 }
    }
}

fn font_of(t: &TextData) -> FontRef<'static> {
    let bytes = match (t.font, t.bold) {
        (0, false) => JAKARTA_REG,
        (0, true) => JAKARTA_BOLD,
        (_, false) => BRICOLAGE,
        (_, true) => BRICOLAGE_BOLD,
    };
    FontRef::try_from_slice(bytes).expect("gömülü yazı tipi")
}

fn line_width<F: Font>(sf: &ab_glyph::PxScaleFont<&F>, line: &str) -> f32 {
    let mut w = 0.0;
    let mut prev = None;
    for c in line.chars() {
        let g = sf.glyph_id(c);
        if let Some(p) = prev {
            w += sf.kern(p, g);
        }
        w += sf.h_advance(g);
        prev = Some(g);
    }
    w
}

/// Eğik yazının yatış katsayısı (yaklaşık 12 derece)
const SHEAR: f32 = 0.21;

/// Metnin kapladığı alan (belge koordinatı)
pub fn bounds(t: &TextData) -> (f32, f32, f32, f32) {
    let font = font_of(t);
    let sf = font.as_scaled(PxScale::from(t.size));
    let lines: Vec<&str> = t.text.split('\n').collect();
    let w = lines.iter().map(|l| line_width(&sf, l)).fold(4.0, f32::max) + if t.italic { t.size * SHEAR } else { 0.0 };
    let h = lines.len() as f32 * t.size * t.line_height;
    let x = match t.align {
        1 => t.x - w / 2.0,
        2 => t.x - w,
        _ => t.x,
    };
    (x, t.y, w, h)
}

pub fn bounds_rect(t: &TextData) -> IRect {
    let (x, y, w, h) = bounds(t);
    IRect::new(x.floor() as i32, y.floor() as i32, (x + w).ceil() as i32 + 1, (y + h).ceil() as i32 + 1)
}

/// Katman boyutunda saydam resme metni çizer
pub fn render(w: u32, h: u32, t: &TextData) -> Pixmap {
    let mut pix = blank(w, h);
    let font = font_of(t);
    let scale = PxScale::from(t.size);
    let sf = font.as_scaled(scale);
    let (pw, ph) = (w as i32, h as i32);
    for (i, line) in t.text.split('\n').enumerate() {
        let lw = line_width(&sf, line);
        let mut x = match t.align {
            1 => t.x - lw / 2.0,
            2 => t.x - lw,
            _ => t.x,
        };
        let base = t.y + i as f32 * t.size * t.line_height + sf.ascent();
        let mut prev = None;
        for c in line.chars() {
            let gid = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, gid);
            }
            let glyph = gid.with_scale_and_position(scale, point(x, base));
            x += sf.h_advance(gid);
            prev = Some(gid);
            let Some(og) = font.outline_glyph(glyph) else { continue };
            let b = og.px_bounds();
            let (bx, by) = (b.min.x as i32, b.min.y as i32);
            og.draw(|gx, gy, cov| {
                let py = by + gy as i32;
                // eğik: taban çizgisinden uzaklaştıkça sağa kaydır
                let lean = if t.italic { ((base - py as f32) * SHEAR).round() as i32 } else { 0 };
                let (px, py) = (bx + gx as i32 + lean, py);
                if px < 0 || py < 0 || px >= pw || py >= ph || cov <= 0.0 {
                    return;
                }
                let o = ((py * pw + px) * 4) as usize;
                let d = pix.data_mut();
                let a = (cov.min(1.0) * 255.0) as u32;
                // src-over, ön-çarpılmış
                let inv = 255 - a;
                for k in 0..3 {
                    let s = t.color[k] as u32 * a / 255;
                    d[o + k] = (s + d[o + k] as u32 * inv / 255).min(255) as u8;
                }
                d[o + 3] = (a + d[o + 3] as u32 * inv / 255).min(255) as u8;
            });
        }
    }
    pix
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_visible_pixels_in_color() {
        let t = TextData { color: [255, 0, 0], ..TextData::new(10.0, 10.0, [255, 0, 0]) };
        let p = render(200, 120, &t);
        let covered = p.data().chunks_exact(4).filter(|c| c[3] > 200).count();
        assert!(covered > 200, "{covered}");
        let any = p.data().chunks_exact(4).find(|c| c[3] == 255).unwrap();
        assert_eq!((any[0], any[1], any[2]), (255, 0, 0));
    }

    #[test]
    fn bounds_grow_with_text_and_align() {
        let mut t = TextData::new(100.0, 10.0, [0; 3]);
        let (x0, _, w0, h0) = bounds(&t);
        assert_eq!(x0, 100.0);
        t.text = "West\nClient".into();
        let (_, _, w1, h1) = bounds(&t);
        assert!(w1 > w0 && h1 > h0 * 1.9);
        t.align = 1;
        let (x2, _, w2, _) = bounds(&t);
        assert!((x2 + w2 / 2.0 - 100.0).abs() < 0.01);
    }

    #[test]
    fn italic_leans_right_at_the_top() {
        let mut t = TextData::new(10.0, 10.0, [255, 255, 255]);
        t.text = "I".into();
        let first_col = |p: &Pixmap, y: u32| (0..200u32).find(|x| p.data()[((y * 200 + x) * 4 + 3) as usize] > 128);
        let n = render(200, 120, &t);
        t.italic = true;
        let i = render(200, 120, &t);
        let top = (10..60).find(|y| first_col(&n, *y).is_some()).unwrap();
        let (a, b) = (first_col(&n, top + 2).unwrap(), first_col(&i, top + 2).unwrap());
        assert!(b > a, "üstte sağa kaymalı: {a} {b}");
    }
}
