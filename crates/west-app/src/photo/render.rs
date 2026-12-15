//! Ekrana çizim: birleştirilmiş görüntüyü görünüm penceresine (yakınlaştırma/kaydırma) örnekler,
//! saydamlık damalısı, seçim sınırı (karıncalar), kırpma karartması ve çizgi bindirmeleri.

use super::doc::IRect;
use super::select::Mask;

#[derive(Clone, Copy, Debug)]
pub struct ViewParams {
    /// fiziksel piksel
    pub w: u32,
    pub h: u32,
    /// mantıksal → fiziksel çarpan
    pub sf: f32,
    /// mantıksal piksel / belge pikseli
    pub scale: f32,
    /// belge (0,0) noktasının görünümdeki mantıksal konumu
    pub off: (f32, f32),
}

impl ViewParams {
    pub fn to_doc(&self, x: f32, y: f32) -> (f32, f32) {
        ((x - self.off.0) / self.scale, (y - self.off.1) / self.scale)
    }
    pub fn to_view(&self, x: f32, y: f32) -> (f32, f32) {
        (x * self.scale + self.off.0, y * self.scale + self.off.1)
    }
}

pub enum Ov {
    /// belge koordinatlı kesikli çizgi
    Poly { pts: Vec<(f32, f32)>, closed: bool },
    /// belge dikdörtgeni dışını karart (kırpma) + üçte bir kılavuzları
    Crop(IRect),
}

const BG: [u8; 3] = [6, 6, 20];

fn put(buf: &mut [u8], w: u32, h: u32, x: i32, y: i32, c: [u8; 3]) {
    if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
        return;
    }
    let o = ((y as u32 * w + x as u32) * 4) as usize;
    buf[o] = c[0];
    buf[o + 1] = c[1];
    buf[o + 2] = c[2];
    buf[o + 3] = 255;
}

fn line(buf: &mut [u8], w: u32, h: u32, a: (f32, f32), b: (f32, f32), dash: bool, phase: &mut u32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let n = dx.abs().max(dy.abs()).ceil().max(1.0) as i32;
    if n > 20000 {
        return;
    }
    for i in 0..=n {
        let t = i as f32 / n as f32;
        let (x, y) = ((a.0 + dx * t).round() as i32, (a.1 + dy * t).round() as i32);
        let on = !dash || (*phase / 4) % 2 == 0;
        let c = if on { [255, 255, 255] } else { [20, 20, 30] };
        put(buf, w, h, x, y, c);
        *phase += 1;
    }
}

/// `comp`: tam boyutlu ön-çarpılmış RGBA birleşik görüntü. Dönen: düz RGBA (fiziksel boyutlu).
pub fn render_view(comp: &[u8], dw: u32, dh: u32, p: &ViewParams, sel: Option<&Mask>, ovs: &[Ov]) -> Vec<u8> {
    let (w, h) = (p.w.max(1), p.h.max(1));
    let mut out = vec![0u8; (w * h * 4) as usize];
    let ps = (p.scale * p.sf).max(1e-4);
    let (ox, oy) = (p.off.0 * p.sf, p.off.1 * p.sf);
    let k = if ps < 1.0 { ((1.0 / ps).ceil() as i32).min(4) } else { 1 };
    let (dwi, dhi) = (dw as i32, dh as i32);
    let crop = ovs.iter().find_map(|o| if let Ov::Crop(r) = o { Some(*r) } else { None });
    for vy in 0..h as i32 {
        for vx in 0..w as i32 {
            let o = ((vy as u32 * w + vx as u32) * 4) as usize;
            let (fx, fy) = ((vx as f32 + 0.5 - ox) / ps, (vy as f32 + 0.5 - oy) / ps);
            let (ix, iy) = (fx.floor() as i32, fy.floor() as i32);
            if ix < 0 || iy < 0 || ix >= dwi || iy >= dhi {
                out[o] = BG[0];
                out[o + 1] = BG[1];
                out[o + 2] = BG[2];
                out[o + 3] = 255;
                continue;
            }
            let mut acc = [0u32; 4];
            let mut cnt = 0u32;
            if k == 1 {
                let s = ((iy * dwi + ix) * 4) as usize;
                acc = [comp[s] as u32, comp[s + 1] as u32, comp[s + 2] as u32, comp[s + 3] as u32];
                cnt = 1;
            } else {
                // ayak izi: [fx - 0.5/ps, fx + 0.5/ps] içinde k×k örnek
                let span = 1.0 / ps;
                for sy in 0..k {
                    for sx in 0..k {
                        let qx = ((fx - span / 2.0 + (sx as f32 + 0.5) / k as f32 * span).floor() as i32).clamp(0, dwi - 1);
                        let qy = ((fy - span / 2.0 + (sy as f32 + 0.5) / k as f32 * span).floor() as i32).clamp(0, dhi - 1);
                        let s = ((qy * dwi + qx) * 4) as usize;
                        for c in 0..4 {
                            acc[c] += comp[s + c] as u32;
                        }
                        cnt += 1;
                    }
                }
            }
            let px = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt, acc[3] / cnt];
            let chk = if ((vx / 8) + (vy / 8)) % 2 == 0 { 46u32 } else { 62u32 };
            let inv = 255 - px[3];
            let mut c = [(px[0] + chk * inv / 255).min(255), (px[1] + (chk - 2) * inv / 255).min(255), (px[2] + (chk + 26) * inv / 255).min(255)];
            if let Some(r) = crop {
                if ix < r.x0 || ix >= r.x1 || iy < r.y0 || iy >= r.y1 {
                    for v in &mut c {
                        *v = *v * 45 / 100;
                    }
                }
            }
            out[o] = c[0] as u8;
            out[o + 1] = c[1] as u8;
            out[o + 2] = c[2] as u8;
            out[o + 3] = 255;
        }
    }
    // seçim sınırı
    if let Some(m) = sel {
        let at = |vx: i32, vy: i32| -> bool {
            let (fx, fy) = ((vx as f32 + 0.5 - ox) / ps, (vy as f32 + 0.5 - oy) / ps);
            m.at(fx.floor() as i32, fy.floor() as i32) > 127
        };
        for vy in 0..h as i32 {
            for vx in 0..w as i32 {
                let a = at(vx, vy);
                if a != at(vx + 1, vy) || a != at(vx, vy + 1) {
                    let on = ((vx + vy) / 4) % 2 == 0;
                    put(&mut out, w, h, vx, vy, if on { [255, 255, 255] } else { [10, 10, 20] });
                }
            }
        }
    }
    // çizgiler
    let map = |x: f32, y: f32| (x * ps + ox, y * ps + oy);
    for o in ovs {
        match o {
            Ov::Poly { pts, closed } => {
                let mut phase = 0;
                for i in 1..pts.len() {
                    line(&mut out, w, h, map(pts[i - 1].0, pts[i - 1].1), map(pts[i].0, pts[i].1), true, &mut phase);
                }
                if *closed && pts.len() > 2 {
                    line(&mut out, w, h, map(pts[pts.len() - 1].0, pts[pts.len() - 1].1), map(pts[0].0, pts[0].1), true, &mut phase);
                }
            }
            Ov::Crop(r) => {
                let mut ph = 0;
                let (x0, y0, x1, y1) = (r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32);
                let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
                for i in 1..corners.len() {
                    line(&mut out, w, h, map(corners[i - 1].0, corners[i - 1].1), map(corners[i].0, corners[i].1), false, &mut ph);
                }
                for t in 1..3 {
                    let f = t as f32 / 3.0;
                    line(&mut out, w, h, map(x0 + (x1 - x0) * f, y0), map(x0 + (x1 - x0) * f, y1), true, &mut ph);
                    line(&mut out, w, h, map(x0, y0 + (y1 - y0) * f), map(x1, y0 + (y1 - y0) * f), true, &mut ph);
                }
            }
        }
    }
    out
}

pub fn rect_poly(r: IRect) -> Vec<(f32, f32)> {
    vec![(r.x0 as f32, r.y0 as f32), (r.x1 as f32, r.y0 as f32), (r.x1 as f32, r.y1 as f32), (r.x0 as f32, r.y1 as f32)]
}

pub fn ellipse_poly(r: IRect) -> Vec<(f32, f32)> {
    let (cx, cy) = ((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
    let (rx, ry) = (r.w() as f32 / 2.0, r.h() as f32 / 2.0);
    (0..64).map(|i| {
        let a = i as f32 / 64.0 * std::f32::consts::TAU;
        (cx + a.cos() * rx, cy + a.sin() * ry)
    }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_roundtrip_and_sampling() {
        let p = ViewParams { w: 40, h: 40, sf: 1.0, scale: 2.0, off: (5.0, 3.0) };
        let (vx, vy) = p.to_view(4.0, 6.0);
        let (dx, dy) = p.to_doc(vx, vy);
        assert!((dx - 4.0).abs() < 1e-4 && (dy - 6.0).abs() < 1e-4);
        // 2×2 belge: sol üst kırmızı
        let comp = [255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        let out = render_view(&comp, 2, 2, &p, None, &[]);
        let px = |x: usize, y: usize| &out[(y * 40 + x) * 4..(y * 40 + x) * 4 + 3];
        assert_eq!(px(6, 4), &[255, 0, 0]);
        assert_eq!(px(8, 4), &[0, 255, 0]);
        assert_eq!(px(0, 0), &BG);
    }

    #[test]
    fn selection_outline_and_crop_dim() {
        let p = ViewParams { w: 20, h: 20, sf: 1.0, scale: 1.0, off: (0.0, 0.0) };
        let mut comp = vec![200u8; 20 * 20 * 4];
        for a in comp.chunks_exact_mut(4) {
            a[3] = 255;
        }
        let sel = Mask::rect(20, 20, IRect::new(5, 5, 15, 15));
        let out = render_view(&comp, 20, 20, &p, Some(&sel), &[]);
        let at = |x: usize, y: usize| out[(y * 20 + x) * 4];
        assert!(at(5, 8) == 255 || at(5, 8) == 10 || at(4, 8) == 255 || at(4, 8) == 10, "kenar çizilmeli");
        assert_eq!(at(10, 10), 200);
        let dim = render_view(&comp, 20, 20, &p, None, &[Ov::Crop(IRect::new(5, 5, 15, 15))]);
        assert!(dim[(1 * 20 + 1) * 4] < 100);
        assert_eq!(dim[(10 * 20 + 10) * 4], 200);
    }

    #[test]
    fn downscale_averages() {
        let p = ViewParams { w: 1, h: 1, sf: 1.0, scale: 0.25, off: (0.0, 0.0) };
        let mut comp = vec![0u8; 4 * 4 * 4];
        for (i, c) in comp.chunks_exact_mut(4).enumerate() {
            let v = if (i % 4 + i / 4) % 2 == 0 { 255 } else { 0 };
            c.copy_from_slice(&[v, v, v, 255]);
        }
        let out = render_view(&comp, 4, 4, &p, None, &[]);
        assert!(out[0] > 90 && out[0] < 170, "{}", out[0]);
    }
}
