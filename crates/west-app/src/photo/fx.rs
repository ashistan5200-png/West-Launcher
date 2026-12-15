//! Ayarlamalar ve filtreler (`fx.ts` ADJUSTMENTS/FILTERS'ın seçilmiş alt kümesi) ve katman efektleri.
//! Her işlem bir `Pixmap` alır, yenisini döndürür (kaynak değişmez); arka plan iş parçacığında çalıştırılır.

use super::doc::{blank, Effects};
use tiny_skia::Pixmap;

// ───────────────────────── bulanıklık ─────────────────────────

/// Bir doğru boyunca kaydırmalı kutu bulanıklığı (`n` örnek, `ch` kanal, `stride` bayt adımı)
fn box_line(src: &[u8], dst: &mut [u8], start: usize, stride: usize, n: usize, ch: usize, r: usize, clamp_edges: bool) {
    let win = (2 * r + 1) as u32;
    let at = |i: i64, c: usize| -> u32 {
        if i < 0 || i >= n as i64 {
            if clamp_edges {
                let j = i.clamp(0, n as i64 - 1) as usize;
                src[start + j * stride + c] as u32
            } else {
                0
            }
        } else {
            src[start + i as usize * stride + c] as u32
        }
    };
    for c in 0..ch {
        let mut sum: u32 = 0;
        for k in -(r as i64)..=(r as i64) {
            sum += at(k, c);
        }
        for i in 0..n {
            dst[start + i * stride + c] = ((sum + win / 2) / win) as u8;
            sum = sum + at(i as i64 + r as i64 + 1, c) - at(i as i64 - r as i64, c);
        }
    }
}

fn box_widths(sigma: f32) -> [usize; 3] {
    // 3 geçişli kutu ≈ gauss (Kovesi): ideal genişlik
    let w_ideal = (12.0 * sigma * sigma / 3.0 + 1.0).sqrt();
    let mut wl = w_ideal.floor() as i32;
    if wl % 2 == 0 {
        wl -= 1;
    }
    let wu = wl + 2;
    let m = ((12.0 * sigma * sigma - 3.0 * (wl * wl) as f32 - 12.0 * wl as f32 - 9.0) / (-4.0 * wl as f32 - 4.0)).round() as i32;
    let mut out = [0usize; 3];
    for (i, o) in out.iter_mut().enumerate() {
        let w = if (i as i32) < m { wl } else { wu };
        *o = ((w.max(1) - 1) / 2) as usize;
    }
    out
}

fn blur_generic(data: &mut Vec<u8>, w: usize, h: usize, ch: usize, sigma: f32, clamp_edges: bool) {
    if sigma <= 0.2 || w == 0 || h == 0 {
        return;
    }
    let mut tmp = data.clone();
    for r in box_widths(sigma) {
        if r == 0 {
            continue;
        }
        for y in 0..h {
            box_line(data, &mut tmp, y * w * ch, ch, w, ch, r, clamp_edges);
        }
        for x in 0..w {
            box_line(&tmp, data, x * ch, w * ch, h, ch, r, clamp_edges);
        }
    }
}

/// Tek kanallı (maske) bulanıklık, kenarlar sıfır
pub fn box_blur_gray(d: &mut Vec<u8>, w: usize, h: usize, sigma: f32) {
    blur_generic(d, w, h, 1, sigma, false);
}

/// RGBA (ön-çarpılmış) bulanıklık
pub fn blur_pixmap(src: &Pixmap, sigma: f32, clamp_edges: bool) -> Pixmap {
    let mut out = src.clone();
    let mut d = out.data().to_vec();
    blur_generic(&mut d, src.width() as usize, src.height() as usize, 4, sigma, clamp_edges);
    out.data_mut().copy_from_slice(&d);
    out
}

// ───────────────────────── piksel yardımcıları ─────────────────────────

fn straight(px: &[u8]) -> [f32; 4] {
    let a = px[3] as f32;
    if a == 0.0 {
        return [0.0; 4];
    }
    let k = 255.0 / a;
    [(px[0] as f32 * k).min(255.0), (px[1] as f32 * k).min(255.0), (px[2] as f32 * k).min(255.0), a]
}

fn put(px: &mut [u8], c: [f32; 3], a: f32) {
    let k = a / 255.0;
    for i in 0..3 {
        px[i] = (c[i].clamp(0.0, 255.0) * k + 0.5) as u8;
    }
}

/// Her pikselin düz rengini dönüştürür; alfa korunur
fn map_rgb(src: &Pixmap, mut f: impl FnMut(usize, usize, [f32; 3]) -> [f32; 3]) -> Pixmap {
    let mut out = src.clone();
    let w = src.width() as usize;
    for (i, px) in out.data_mut().chunks_exact_mut(4).enumerate() {
        if px[3] == 0 {
            continue;
        }
        let s = straight(px);
        let c = f(i % w, i / w, [s[0], s[1], s[2]]);
        put(px, c, s[3]);
    }
    out
}

fn lut_map(src: &Pixmap, r: &[u8; 256], g: &[u8; 256], b: &[u8; 256]) -> Pixmap {
    map_rgb(src, |_, _, c| [r[c[0] as usize] as f32, g[c[1] as usize] as f32, b[c[2] as usize] as f32])
}

fn mk_lut(f: impl Fn(f32) -> f32) -> [u8; 256] {
    let mut l = [0u8; 256];
    for (i, v) in l.iter_mut().enumerate() {
        *v = f(i as f32).round().clamp(0.0, 255.0) as u8;
    }
    l
}

fn luma(c: [f32; 3]) -> f32 {
    0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
}

fn rgb_to_hsl(c: [f32; 3]) -> [f32; 3] {
    let (r, g, b) = (c[0] / 255.0, c[1] / 255.0, c[2] / 255.0);
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    if mx == mn {
        return [0.0, 0.0, l];
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [h / 6.0, s, l]
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> [f32; 3] {
    if s == 0.0 {
        return [l * 255.0; 3];
    }
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |t: f32| {
        let t = (t + 1.0).rem_euclid(1.0);
        255.0
            * if t < 1.0 / 6.0 {
                p + (q - p) * 6.0 * t
            } else if t < 0.5 {
                q
            } else if t < 2.0 / 3.0 {
                p + (q - p) * (2.0 / 3.0 - t) * 6.0
            } else {
                p
            }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0)]
}

/// Monoton kübik eğri (Fritsch–Carlson) → 256'lık tablo
pub fn curve_lut(points: &[(f32, f32)]) -> [u8; 256] {
    let mut p: Vec<(f32, f32)> = points.to_vec();
    p.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let n = p.len();
    if n < 2 {
        return mk_lut(|v| v);
    }
    let dx: Vec<f32> = (0..n - 1).map(|i| (p[i + 1].0 - p[i].0).max(1e-6)).collect();
    let m: Vec<f32> = (0..n - 1).map(|i| (p[i + 1].1 - p[i].1) / dx[i]).collect();
    let mut t = vec![m[0]];
    for i in 1..n - 1 {
        t.push(if m[i - 1] * m[i] <= 0.0 { 0.0 } else { (m[i - 1] + m[i]) / 2.0 });
    }
    t.push(m[n - 2]);
    for i in 0..n - 1 {
        if m[i] == 0.0 {
            t[i] = 0.0;
            t[i + 1] = 0.0;
            continue;
        }
        let (a, b) = (t[i] / m[i], t[i + 1] / m[i]);
        let s = a * a + b * b;
        if s > 9.0 {
            let k = 3.0 / s.sqrt();
            t[i] = k * a * m[i];
            t[i + 1] = k * b * m[i];
        }
    }
    mk_lut(|x| {
        if x <= p[0].0 {
            return p[0].1;
        }
        if x >= p[n - 1].0 {
            return p[n - 1].1;
        }
        let mut i = 0;
        while x > p[i + 1].0 {
            i += 1;
        }
        let h = dx[i];
        let u = (x - p[i].0) / h;
        let (u2, u3) = (u * u, u * u * u);
        (2.0 * u3 - 3.0 * u2 + 1.0) * p[i].1 + (u3 - 2.0 * u2 + u) * h * t[i] + (-2.0 * u3 + 3.0 * u2) * p[i + 1].1 + (u3 - u2) * h * t[i + 1]
    })
}

// ───────────────────────── işlem tablosu ─────────────────────────

pub struct ParamDef {
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
}

pub struct OpDef {
    pub id: &'static str,
    pub label: &'static str,
    pub params: &'static [ParamDef],
    /// Arayüzde gösterilen parametre sayısı (kalanı gizli)
    pub shown: usize,
}

const fn p(label: &'static str, min: f32, max: f32, def: f32) -> ParamDef {
    ParamDef { label, min, max, def }
}

pub static OPS: &[OpDef] = &[
    OpDef { id: "bc", label: "Parlaklık / Kontrast", params: &[p("Parlaklık", -150.0, 150.0, 0.0), p("Kontrast", -100.0, 100.0, 0.0)], shown: 2 },
    OpDef { id: "exposure", label: "Pozlama", params: &[p("Pozlama (EV)", -5.0, 5.0, 0.0), p("Ofset", -50.0, 50.0, 0.0), p("Gama düzeltme", 0.1, 3.0, 1.0)], shown: 3 },
    OpDef { id: "saturation", label: "Doygunluk / Canlılık", params: &[p("Doygunluk", -100.0, 100.0, 0.0), p("Canlılık", -100.0, 100.0, 0.0)], shown: 2 },
    OpDef { id: "hsl", label: "Ton / Açıklık", params: &[p("Ton", -180.0, 180.0, 0.0), p("Açıklık", -100.0, 100.0, 0.0)], shown: 2 },
    OpDef { id: "temp", label: "Sıcaklık / Renk tonu", params: &[p("Sıcaklık", -100.0, 100.0, 0.0), p("Renk tonu", -100.0, 100.0, 0.0)], shown: 2 },
    OpDef {
        id: "levels",
        label: "Seviyeler",
        params: &[p("Giriş siyah", 0.0, 253.0, 0.0), p("Gama", 0.1, 5.0, 1.0), p("Giriş beyaz", 2.0, 255.0, 255.0), p("Çıkış siyah", 0.0, 255.0, 0.0), p("Çıkış beyaz", 0.0, 255.0, 255.0)],
        shown: 5,
    },
    OpDef { id: "curves", label: "Eğriler", params: &[p("Gölgeler", -64.0, 64.0, 0.0), p("Orta tonlar", -64.0, 64.0, 0.0), p("Vurgular", -64.0, 64.0, 0.0)], shown: 3 },
    OpDef { id: "gray", label: "Rengi kaldır", params: &[], shown: 0 },
    OpDef { id: "sepia", label: "Sepya", params: &[], shown: 0 },
    OpDef { id: "invert", label: "Tersine çevir", params: &[], shown: 0 },
    OpDef { id: "posterize", label: "Posterleştir", params: &[p("Seviye", 2.0, 32.0, 6.0)], shown: 1 },
    OpDef { id: "blur", label: "Bulanıklaştır", params: &[p("Yarıçap (px)", 0.5, 60.0, 4.0)], shown: 1 },
    OpDef { id: "sharpen", label: "Keskinleştir", params: &[p("Miktar (%)", 1.0, 400.0, 100.0), p("Yarıçap", 0.5, 20.0, 1.4)], shown: 2 },
    OpDef { id: "pixelate", label: "Mozaik", params: &[p("Hücre boyutu", 2.0, 120.0, 12.0)], shown: 1 },
    OpDef { id: "vignette", label: "Vinyet", params: &[p("Miktar", -100.0, 100.0, 45.0), p("Boyut", 0.0, 100.0, 50.0), p("Yumuşaklık", 1.0, 100.0, 60.0)], shown: 3 },
    OpDef { id: "noise", label: "Gürültü ekle", params: &[p("Miktar", 1.0, 100.0, 12.0)], shown: 1 },
    // basit mod: klasik "Ayarla" paneli (son parametre gizli: sepya)
    OpDef {
        id: "simple",
        label: "Ayarla",
        params: &[p("Parlaklık", -100.0, 100.0, 0.0), p("Kontrast", -100.0, 100.0, 0.0), p("Doygunluk", -100.0, 100.0, 0.0), p("Sıcaklık", -100.0, 100.0, 0.0), p("Vinyet", 0.0, 100.0, 0.0), p("Sepya", 0.0, 1.0, 0.0)],
        shown: 5,
    },
];

pub fn op_index(id: &str) -> Option<usize> {
    OPS.iter().position(|o| o.id == id)
}

pub fn defaults(op: &OpDef) -> Vec<f32> {
    op.params.iter().map(|p| p.def).collect()
}

pub fn is_neutral(op: &OpDef, v: &[f32]) -> bool {
    op.params.iter().zip(v).all(|(p, x)| (p.def - x).abs() < 1e-4) && !op.params.is_empty()
}

struct Rng(u32);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32).clamp(1e-6, 1.0)
    }
    fn normal(&mut self) -> f32 {
        (-2.0 * self.next().ln()).sqrt() * (std::f32::consts::TAU * self.next()).cos()
    }
}

fn vignette(src: &Pixmap, amount: f32, size: f32, soft: f32) -> Pixmap {
    let (w, h) = (src.width() as f32, src.height() as f32);
    let rmax = (w * w + h * h).sqrt() / 2.0;
    let inner = rmax * (0.2 + size / 100.0 * 0.7);
    let outer = (inner + rmax * (soft / 100.0) * 0.9 + 1.0).min(rmax * 1.3).max(inner + 1.0);
    let a = amount / 100.0;
    let mut out = src.clone();
    let wi = src.width() as usize;
    for (i, px) in out.data_mut().chunks_exact_mut(4).enumerate() {
        if px[3] == 0 {
            continue;
        }
        let (x, y) = ((i % wi) as f32 + 0.5 - w / 2.0, (i / wi) as f32 + 0.5 - h / 2.0);
        let d = (x * x + y * y).sqrt();
        let t = ((d - inner) / (outer - inner)).clamp(0.0, 1.0) * a.abs();
        if t <= 0.0 {
            continue;
        }
        let al = px[3] as f32;
        for c in 0..3 {
            let v = px[c] as f32;
            // koyu: siyaha, açık: beyaza (ön-çarpılmış beyaz = alfa)
            let target = if a > 0.0 { 0.0 } else { al };
            px[c] = (v + (target - v) * t + 0.5) as u8;
        }
    }
    out
}

/// Canlı önizleme için en çok bu kadar piksel üzerinde çalışılır; büyük resimler küçültülüp sonuç geri büyütülür
pub const PREVIEW_PIXELS: usize = 1_000_000;

fn resample(p: &Pixmap, w: u32, h: u32) -> Pixmap {
    let mut dst = super::doc::blank(w, h);
    let t = tiny_skia::Transform::from_scale(w as f32 / p.width() as f32, h as f32 / p.height() as f32);
    let paint = tiny_skia::PixmapPaint { quality: tiny_skia::FilterQuality::Bilinear, ..Default::default() };
    dst.draw_pixmap(0, 0, p.as_ref(), &paint, t, None);
    dst
}

/// Önizleme için küçültme oranı (1 = tam boyut)
pub fn preview_factor(w: u32, h: u32) -> u32 {
    let n = (w as usize) * (h as usize);
    if n <= PREVIEW_PIXELS {
        1
    } else {
        ((n as f32 / PREVIEW_PIXELS as f32).sqrt().ceil() as u32).max(2)
    }
}

/// Büyük resimlerde küçültülmüş kopya üzerinde çalışan hızlı önizleme (sonuç tam boyutludur, biraz yumuşak olabilir).
/// Piksel cinsinden parametreler (bulanıklık, mozaik, keskinleştirme yarıçapı) küçültmeye göre ayarlanır.
pub fn run_preview(op: &OpDef, v: &[f32], src: &Pixmap) -> Pixmap {
    let f = preview_factor(src.width(), src.height());
    if f == 1 {
        return run(op, v, src);
    }
    let (sw, sh) = (src.width().div_ceil(f), src.height().div_ceil(f));
    let small = resample(src, sw, sh);
    let mut vv: Vec<f32> = (0..op.params.len()).map(|i| v.get(i).copied().unwrap_or(op.params[i].def)).collect();
    let k = 1.0 / f as f32;
    match op.id {
        "blur" | "pixelate" => vv[0] = (vv[0] * k).max(if op.id == "pixelate" { 1.0 } else { 0.3 }),
        "sharpen" => vv[1] = (vv[1] * k).max(0.3),
        _ => {}
    }
    resample(&run(op, &vv, &small), src.width(), src.height())
}

/// İşlemi çalıştırır. `v` parametre değerleri (eksikse varsayılan).
pub fn run(op: &OpDef, v: &[f32], src: &Pixmap) -> Pixmap {
    let g = |i: usize| v.get(i).copied().unwrap_or_else(|| op.params.get(i).map(|p| p.def).unwrap_or(0.0));
    match op.id {
        "bc" => {
            let c = g(1) * 1.275;
            let f = (259.0 * (c + 255.0)) / (255.0 * (259.0 - c));
            let l = mk_lut(|x| (x - 128.0) * f + 128.0 + g(0));
            lut_map(src, &l, &l, &l)
        }
        "exposure" => {
            let k = 2f32.powf(g(0));
            let l = mk_lut(|x| ((x / 255.0 * k + g(1) / 100.0).max(0.0)).powf(1.0 / g(2).max(0.05)) * 255.0);
            lut_map(src, &l, &l, &l)
        }
        "saturation" => {
            let (sat, vib) = (g(0) / 100.0, g(1) / 100.0);
            map_rgb(src, |_, _, c| {
                let mx = c[0].max(c[1]).max(c[2]);
                let mn = c[0].min(c[1]).min(c[2]);
                let avg = (c[0] + c[1] + c[2]) / 3.0;
                let amt = sat + vib * (1.0 - (mx - mn) / 255.0) * 1.5;
                [c[0] + (c[0] - avg) * amt, c[1] + (c[1] - avg) * amt, c[2] + (c[2] - avg) * amt]
            })
        }
        "hsl" => {
            let (dh, dl) = (g(0) / 360.0, g(1) / 100.0);
            map_rgb(src, |_, _, c| {
                let [h, s, mut l] = rgb_to_hsl(c);
                l = if dl > 0.0 { l + (1.0 - l) * dl } else { l * (1.0 + dl) };
                hsl_to_rgb((h + dh + 1.0).rem_euclid(1.0), s, l)
            })
        }
        "temp" => {
            let (t, ti) = (g(0) * 0.5, g(1) * 0.4);
            map_rgb(src, |_, _, c| [c[0] + t, c[1] - ti, c[2] - t])
        }
        "levels" => {
            let (ib, iw, gm, ob, ow) = (g(0), g(2).max(g(0) + 1.0), g(1).max(0.05), g(3), g(4));
            let l = mk_lut(|x| ob + ((x - ib) / (iw - ib)).clamp(0.0, 1.0).powf(1.0 / gm) * (ow - ob));
            lut_map(src, &l, &l, &l)
        }
        "curves" => {
            let l = curve_lut(&[(0.0, 0.0), (64.0, 64.0 + g(0)), (128.0, 128.0 + g(1)), (192.0, 192.0 + g(2)), (255.0, 255.0)]);
            lut_map(src, &l, &l, &l)
        }
        "gray" => map_rgb(src, |_, _, c| [luma(c); 3]),
        "sepia" => map_rgb(src, |_, _, c| {
            [0.393 * c[0] + 0.769 * c[1] + 0.189 * c[2], 0.349 * c[0] + 0.686 * c[1] + 0.168 * c[2], 0.272 * c[0] + 0.534 * c[1] + 0.131 * c[2]]
        }),
        "invert" => {
            let l = mk_lut(|x| 255.0 - x);
            lut_map(src, &l, &l, &l)
        }
        "posterize" => {
            let n = (g(0).round() - 1.0).max(1.0);
            let l = mk_lut(|x| (x / 255.0 * n).round() * (255.0 / n));
            lut_map(src, &l, &l, &l)
        }
        "blur" => blur_pixmap(src, g(0), true),
        "sharpen" => {
            let bl = blur_pixmap(src, g(1), true);
            let a = g(0) / 100.0;
            let mut out = src.clone();
            for ((o, s), b) in out.data_mut().chunks_exact_mut(4).zip(src.data().chunks_exact(4)).zip(bl.data().chunks_exact(4)) {
                for c in 0..3 {
                    let v = s[c] as f32 + (s[c] as f32 - b[c] as f32) * a;
                    o[c] = v.clamp(0.0, s[3] as f32) as u8;
                }
            }
            out
        }
        "pixelate" => {
            let cell = g(0).round().max(1.0) as usize;
            let (w, h) = (src.width() as usize, src.height() as usize);
            let mut out = src.clone();
            let d = src.data();
            let o = out.data_mut();
            for cy in (0..h).step_by(cell) {
                for cx in (0..w).step_by(cell) {
                    let (x1, y1) = ((cx + cell).min(w), (cy + cell).min(h));
                    let mut s = [0u32; 4];
                    for y in cy..y1 {
                        for x in cx..x1 {
                            let i = (y * w + x) * 4;
                            for c in 0..4 {
                                s[c] += d[i + c] as u32;
                            }
                        }
                    }
                    let n = ((x1 - cx) * (y1 - cy)) as u32;
                    let avg = [(s[0] / n) as u8, (s[1] / n) as u8, (s[2] / n) as u8, (s[3] / n) as u8];
                    for y in cy..y1 {
                        for x in cx..x1 {
                            let i = (y * w + x) * 4;
                            o[i..i + 4].copy_from_slice(&avg);
                        }
                    }
                }
            }
            out
        }
        "vignette" => vignette(src, g(0), g(1), g(2)),
        "noise" => {
            let a = g(0) * 1.2;
            let mut rng = Rng(0x9E37_79B9);
            map_rgb(src, |_, _, c| {
                let n = rng.normal() * a;
                [c[0] + n, c[1] + n, c[2] + n]
            })
        }
        "simple" => simple(src, v),
        _ => src.clone(),
    }
}

/// Klasik düzenleyicinin "Ayarla" paneli (`imageEdit.ts applyAdjust` + vinyet)
fn simple(src: &Pixmap, v: &[f32]) -> Pixmap {
    let g = |i: usize| v.get(i).copied().unwrap_or(0.0);
    let (b, c, s, warm, vig, sepia) = (1.0 + g(0) / 100.0, 1.0 + g(1) / 100.0, 1.0 + g(2) / 100.0, g(3) * 0.35, g(4), g(5) > 0.5);
    let lut = mk_lut(|i| (i * b - 128.0) * c + 128.0);
    let mut out = map_rgb(src, |_, _, col| {
        let (mut r, mut gg, mut bl) = (lut[col[0] as usize] as f32, lut[col[1] as usize] as f32, lut[col[2] as usize] as f32);
        if s != 1.0 {
            let gray = 0.2126 * r + 0.7152 * gg + 0.0722 * bl;
            r = gray + (r - gray) * s;
            gg = gray + (gg - gray) * s;
            bl = gray + (bl - gray) * s;
        }
        if sepia {
            let (sr, sg, sb) = (0.393 * r + 0.769 * gg + 0.189 * bl, 0.349 * r + 0.686 * gg + 0.168 * bl, 0.272 * r + 0.534 * gg + 0.131 * bl);
            r = sr;
            gg = sg;
            bl = sb;
        }
        [r + warm, gg, bl - warm]
    });
    if vig > 0.0 {
        let (w, h) = (src.width() as f32, src.height() as f32);
        let (r0, r1) = (w.min(h) * 0.35, (w * w + h * h).sqrt() / 2.0);
        let wi = src.width() as usize;
        for (i, px) in out.data_mut().chunks_exact_mut(4).enumerate() {
            let (x, y) = ((i % wi) as f32 + 0.5 - w / 2.0, (i / wi) as f32 + 0.5 - h / 2.0);
            let t = (((x * x + y * y).sqrt() - r0) / (r1 - r0)).clamp(0.0, 1.0) * (vig / 100.0) * 0.75;
            for k in 0..3 {
                px[k] = (px[k] as f32 * (1.0 - t) + 0.5) as u8;
            }
        }
    }
    out
}

// ───────────────────────── katman efektleri ─────────────────────────

fn silhouette(src: &Pixmap, color: [u8; 3], opacity: f32) -> Pixmap {
    let mut out = blank(src.width(), src.height());
    for (o, s) in out.data_mut().chunks_exact_mut(4).zip(src.data().chunks_exact(4)) {
        let a = s[3] as f32 / 255.0 * opacity;
        if a > 0.0 {
            o[0] = (color[0] as f32 * a) as u8;
            o[1] = (color[1] as f32 * a) as u8;
            o[2] = (color[2] as f32 * a) as u8;
            o[3] = (a * 255.0) as u8;
        }
    }
    out
}

/// `dst` üzerine `src`'yi (dx, dy) kaydırarak normal kipte bindirir
pub fn over_offset(dst: &mut Pixmap, src: &Pixmap, dx: i32, dy: i32) {
    let (w, h) = (dst.width() as i32, dst.height() as i32);
    let sd = src.data();
    let dd = dst.data_mut();
    for y in 0..h {
        let sy = y - dy;
        if sy < 0 || sy >= h {
            continue;
        }
        for x in 0..w {
            let sx = x - dx;
            if sx < 0 || sx >= w {
                continue;
            }
            let si = ((sy * w + sx) * 4) as usize;
            let sa = sd[si + 3] as u32;
            if sa == 0 {
                continue;
            }
            let di = ((y * w + x) * 4) as usize;
            let inv = 255 - sa;
            for c in 0..4 {
                dd[di + c] = (sd[si + c] as u32 + (dd[di + c] as u32 * inv + 127) / 255).min(255) as u8;
            }
        }
    }
}

/// Katmanın gölge, parıltı ve dış çizgi efektleriyle birlikte tek resmi
pub fn with_effects(src: &Pixmap, fx: &Effects) -> Pixmap {
    let mut out = blank(src.width(), src.height());
    if let Some(s) = fx.shadow {
        let sil = silhouette(src, s.color, s.opacity);
        let b = blur_pixmap(&sil, s.blur / 2.0, false);
        over_offset(&mut out, &b, s.dx.round() as i32, s.dy.round() as i32);
    }
    if let Some(gl) = fx.glow {
        let sil = silhouette(src, gl.color, gl.opacity);
        let b = blur_pixmap(&sil, gl.blur / 2.0, false);
        over_offset(&mut out, &b, 0, 0);
        over_offset(&mut out, &b, 0, 0);
    }
    if let Some(st) = fx.stroke.filter(|s| s.width > 0.0) {
        let sil = silhouette(src, st.color, 1.0);
        let n = ((st.width * 4.0).round() as usize).max(12);
        for i in 0..n {
            let a = i as f32 / n as f32 * std::f32::consts::TAU;
            over_offset(&mut out, &sil, (a.cos() * st.width).round() as i32, (a.sin() * st.width).round() as i32);
        }
    }
    over_offset(&mut out, src, 0, 0);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo::doc::{Outline, Shadow};

    fn solid(w: u32, h: u32, c: [u8; 4]) -> Pixmap {
        let mut p = blank(w, h);
        for px in p.data_mut().chunks_exact_mut(4) {
            px.copy_from_slice(&c);
        }
        p
    }

    fn op(id: &str) -> &'static OpDef {
        &OPS[op_index(id).unwrap()]
    }

    #[test]
    fn brightness_and_invert() {
        let p = solid(2, 2, [100, 100, 100, 255]);
        let b = run(op("bc"), &[50.0, 0.0], &p);
        assert_eq!(b.data()[0], 150);
        let i = run(op("invert"), &[], &p);
        assert_eq!(&i.data()[0..4], &[155, 155, 155, 255]);
    }

    #[test]
    fn defaults_are_identity() {
        let mut p = blank(3, 3);
        for (i, px) in p.data_mut().chunks_exact_mut(4).enumerate() {
            px.copy_from_slice(&[(i * 20) as u8, 90, 200, 255]);
        }
        for id in ["bc", "saturation", "hsl", "temp", "levels", "curves", "simple"] {
            let o = op(id);
            let r = run(o, &defaults(o), &p);
            for (a, b) in r.data().iter().zip(p.data()) {
                assert!((*a as i32 - *b as i32).abs() <= 1, "{id}");
            }
        }
    }

    #[test]
    fn alpha_is_preserved_and_premultiplied_valid() {
        let p = solid(2, 1, [60, 30, 15, 120]);
        for o in OPS {
            let r = run(o, &defaults(o), &p);
            for px in r.data().chunks_exact(4) {
                assert_eq!(px[3], 120, "{}", o.id);
                assert!(px[0] <= px[3] && px[1] <= px[3] && px[2] <= px[3], "{}", o.id);
            }
        }
    }

    #[test]
    fn gray_blur_posterize_pixelate() {
        let g = run(op("gray"), &[], &solid(1, 1, [255, 0, 0, 255]));
        assert!((g.data()[0] as i32 - 76).abs() <= 1);
        // bulanıklık düz resmi değiştirmez (kenarlar dahil)
        let b = run(op("blur"), &[5.0], &solid(20, 20, [10, 200, 90, 255]));
        assert!(b.data().chunks_exact(4).all(|p| (p[1] as i32 - 200).abs() <= 1));
        // bulanıklık keskin kenarı yumuşatır
        let mut e = blank(20, 1);
        for x in 10..20 {
            e.data_mut()[x * 4..x * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
        }
        let be = run(op("blur"), &[2.0], &e);
        let mid = be.data()[9 * 4];
        assert!(mid > 0 && mid < 255, "{mid}");
        let px = run(op("pixelate"), &[4.0], &e);
        assert_eq!(px.data()[0], px.data()[3 * 4]);
    }

    #[test]
    fn vignette_darkens_corners_only() {
        let r = run(op("vignette"), &[100.0, 20.0, 40.0], &solid(40, 40, [200, 200, 200, 255]));
        assert!(r.data()[0] < 150, "köşe koyulaşmalı");
        let c = (20 * 40 + 20) * 4;
        assert!(r.data()[c] >= 199, "merkez korunmalı");
    }

    #[test]
    fn simple_presets_work() {
        let o = op("simple");
        let r = run(o, &[0.0, 0.0, -100.0, 0.0, 0.0, 0.0], &solid(1, 1, [255, 0, 0, 255]));
        let d = r.data();
        assert!((d[0] as i32 - d[1] as i32).abs() <= 2 && (d[1] as i32 - d[2] as i32).abs() <= 2, "gri olmalı");
    }

    #[test]
    fn curve_lut_identity_and_boost() {
        let id = curve_lut(&[(0.0, 0.0), (255.0, 255.0)]);
        assert!(id.iter().enumerate().all(|(i, v)| (*v as i32 - i as i32).abs() <= 1));
        let boost = curve_lut(&[(0.0, 0.0), (128.0, 160.0), (255.0, 255.0)]);
        assert!(boost[128] >= 158 && boost[0] == 0 && boost[255] == 255);
    }

    #[test]
    fn effects_draw_shadow_and_stroke() {
        let mut p = blank(30, 30);
        for y in 10..16 {
            for x in 10..16 {
                p.data_mut()[(y * 30 + x) * 4..(y * 30 + x) * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
            }
        }
        let fx = Effects { shadow: Some(Shadow { dx: 6.0, dy: 6.0, blur: 2.0, color: [0, 0, 0], opacity: 1.0 }), glow: None, stroke: Some(Outline { width: 2.0, color: [0, 255, 0] }) };
        let r = with_effects(&p, &fx);
        let at = |x: usize, y: usize| r.data()[(y * 30 + x) * 4 + 3];
        assert_eq!(at(12, 12), 255);
        assert!(at(17, 12) > 0, "çizgi sağda görünmeli");
        assert!(at(19, 19) > 100, "gölge sağ altta olmalı");
        assert_eq!(at(2, 2), 0);
    }

    #[test]
    fn preview_downscales_big_images_but_keeps_size() {
        let mut p = Pixmap::new(1600, 1200).unwrap();
        for px in p.data_mut().chunks_exact_mut(4) {
            px.copy_from_slice(&[100, 100, 100, 255]);
        }
        assert_eq!(preview_factor(1600, 1200), 2);
        assert_eq!(preview_factor(800, 600), 1);
        let op = &OPS[op_index("bc").unwrap()];
        let out = run_preview(op, &[40.0, 0.0], &p);
        assert_eq!((out.width(), out.height()), (1600, 1200));
        assert!(out.data()[0] > 130);
    }
}
