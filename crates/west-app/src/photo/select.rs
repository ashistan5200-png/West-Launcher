//! Seçim maskeleri: dikdörtgen, elips, kement, sihirli değnek (taşma), birleştirme, tersleme, yumuşatma, genişletme.

use super::doc::IRect;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

/// 0..255 kapsama maskesi (tam belge boyutunda)
#[derive(Clone, Debug, PartialEq)]
pub struct Mask {
    pub w: u32,
    pub h: u32,
    pub data: Vec<u8>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SelMode {
    New,
    Add,
    Sub,
    Intersect,
}

impl Mask {
    pub fn empty(w: u32, h: u32) -> Mask {
        Mask { w, h, data: vec![0; (w * h) as usize] }
    }

    pub fn full(w: u32, h: u32) -> Mask {
        Mask { w, h, data: vec![255; (w * h) as usize] }
    }

    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            0
        } else {
            self.data[(y as u32 * self.w + x as u32) as usize]
        }
    }

    fn from_pixmap_alpha(p: &Pixmap) -> Mask {
        Mask { w: p.width(), h: p.height(), data: p.data().chunks_exact(4).map(|c| c[3]).collect() }
    }

    pub fn rect(w: u32, h: u32, r: IRect) -> Mask {
        let mut m = Mask::empty(w, h);
        let r = r.clamp(w, h);
        for y in r.y0..r.y1 {
            let o = (y as u32 * w) as usize;
            for v in &mut m.data[o + r.x0 as usize..o + r.x1 as usize] {
                *v = 255;
            }
        }
        m
    }

    fn fill_path(w: u32, h: u32, build: impl FnOnce(&mut PathBuilder)) -> Mask {
        let mut pb = PathBuilder::new();
        build(&mut pb);
        let mut pix = Pixmap::new(w.max(1), h.max(1)).unwrap_or_else(|| Pixmap::new(1, 1).expect("1x1 pixmap"));
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color_rgba8(255, 255, 255, 255);
            paint.anti_alias = true;
            pix.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
        Mask::from_pixmap_alpha(&pix)
    }

    pub fn ellipse(w: u32, h: u32, r: IRect) -> Mask {
        if r.is_empty() {
            return Mask::empty(w, h);
        }
        let rect = tiny_skia::Rect::from_ltrb(r.x0 as f32, r.y0 as f32, r.x1 as f32, r.y1 as f32);
        Mask::fill_path(w, h, |pb| {
            if let Some(rc) = rect {
                pb.push_oval(rc);
            }
        })
    }

    pub fn polygon(w: u32, h: u32, pts: &[(f32, f32)]) -> Mask {
        if pts.len() < 3 {
            return Mask::empty(w, h);
        }
        Mask::fill_path(w, h, |pb| {
            pb.move_to(pts[0].0, pts[0].1);
            for p in &pts[1..] {
                pb.line_to(p.0, p.1);
            }
            pb.close();
        })
    }

    /// Sihirli değnek / kova: başlangıç pikseline renk toleransı içindeki pikseller.
    /// `tol` 0..255 (klasikteki gibi dört kanal toplamı ≤ tol*4). Girdi ön-çarpılmış; karşılaştırma düz renkle yapılır.
    pub fn flood(data: &[u8], w: u32, h: u32, sx: i32, sy: i32, tol: u32, contiguous: bool) -> Mask {
        let mut m = Mask::empty(w, h);
        if sx < 0 || sy < 0 || sx >= w as i32 || sy >= h as i32 {
            return m;
        }
        let straight = |i: usize| -> [i32; 4] {
            let k = i * 4;
            let a = data[k + 3] as i32;
            if a == 0 {
                return [0, 0, 0, 0];
            }
            let up = |v: u8| ((v as i32 * 255 + a / 2) / a).min(255);
            [up(data[k]), up(data[k + 1]), up(data[k + 2]), a]
        };
        let s0 = straight((sy as u32 * w + sx as u32) as usize);
        let t = tol as i32 * 4;
        let near = |i: usize| {
            let c = straight(i);
            (c[0] - s0[0]).abs() + (c[1] - s0[1]).abs() + (c[2] - s0[2]).abs() + (c[3] - s0[3]).abs() <= t
        };
        let (w_us, h_us) = (w as usize, h as usize);
        if !contiguous {
            for i in 0..w_us * h_us {
                if near(i) {
                    m.data[i] = 255;
                }
            }
            return m;
        }
        let mut stack: Vec<usize> = Vec::with_capacity(1024);
        let start = sy as usize * w_us + sx as usize;
        stack.push(start);
        m.data[start] = 255;
        while let Some(i) = stack.pop() {
            let (x, y) = (i % w_us, i / w_us);
            let mut nb = [usize::MAX; 4];
            if x > 0 {
                nb[0] = i - 1;
            }
            if x + 1 < w_us {
                nb[1] = i + 1;
            }
            if y > 0 {
                nb[2] = i - w_us;
            }
            if y + 1 < h_us {
                nb[3] = i + w_us;
            }
            for n in nb {
                if n != usize::MAX && m.data[n] == 0 && near(n) {
                    m.data[n] = 255;
                    stack.push(n);
                }
            }
        }
        m
    }

    pub fn combine(old: Option<&Mask>, next: Mask, mode: SelMode) -> Option<Mask> {
        let Some(old) = old.filter(|_| mode != SelMode::New) else {
            return if mode == SelMode::Sub { None } else { Some(next) };
        };
        let mut out = old.clone();
        for (o, n) in out.data.iter_mut().zip(next.data.iter()) {
            *o = match mode {
                SelMode::Add => (*o).max(*n),
                SelMode::Sub => ((*o as u32 * (255 - *n as u32) + 127) / 255) as u8,
                SelMode::Intersect => ((*o as u32 * *n as u32 + 127) / 255) as u8,
                SelMode::New => *n,
            };
        }
        Some(out)
    }

    pub fn invert(&self) -> Mask {
        Mask { w: self.w, h: self.h, data: self.data.iter().map(|v| 255 - v).collect() }
    }

    pub fn bounds(&self) -> Option<IRect> {
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, -1, -1);
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                if self.data[(y as u32 * self.w + x as u32) as usize] > 8 {
                    x0 = x0.min(x);
                    x1 = x1.max(x);
                    y0 = y0.min(y);
                    y1 = y1.max(y);
                }
            }
        }
        (x1 >= 0).then(|| IRect::new(x0, y0, x1 + 1, y1 + 1))
    }

    pub fn is_empty(&self) -> bool {
        self.data.iter().all(|v| *v == 0)
    }

    /// Yumuşatma: kutu bulanıklığı ×3
    pub fn feather(&self, r: f32) -> Mask {
        if r <= 0.3 {
            return self.clone();
        }
        let mut d = self.data.clone();
        super::fx::box_blur_gray(&mut d, self.w as usize, self.h as usize, r);
        Mask { w: self.w, h: self.h, data: d }
    }

    /// Genişlet (+px) / daralt (−px): bulanıklaştırıp eşikle (klasikteki growSel)
    pub fn grow(&self, px: f32) -> Mask {
        let b = self.feather(px.abs());
        let th = if px > 0.0 { 8 } else { 247 };
        Mask { w: self.w, h: self.h, data: b.data.iter().map(|v| if *v > th { 255 } else { 0 }).collect() }
    }
}

/// `edited` resmini yalnızca seçili alanda `orig` ile karıştırır (yumuşak kenarlar dahil), ön-çarpılmış RGBA
pub fn through_sel(orig: &Pixmap, edited: &Pixmap, sel: Option<&Mask>) -> Pixmap {
    let Some(sel) = sel else { return edited.clone() };
    let mut out = orig.clone();
    for ((o, e), m) in out.data_mut().chunks_exact_mut(4).zip(edited.data().chunks_exact(4)).zip(sel.data.iter()) {
        let m = *m as u32;
        if m == 0 {
            continue;
        }
        for c in 0..4 {
            o[c] = ((o[c] as u32 * (255 - m) + e[c] as u32 * m + 127) / 255) as u8;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn img(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Vec<u8> {
        let mut v = Vec::new();
        for y in 0..h {
            for x in 0..w {
                v.extend_from_slice(&f(x, y));
            }
        }
        v
    }

    #[test]
    fn flood_contiguous_vs_global() {
        // iki kırmızı alan, ortada mavi duvar
        let d = img(7, 3, |x, _| if x == 3 { [0, 0, 255, 255] } else { [255, 0, 0, 255] });
        let c = Mask::flood(&d, 7, 3, 0, 1, 10, true);
        assert_eq!(c.at(2, 1), 255);
        assert_eq!(c.at(3, 1), 0);
        assert_eq!(c.at(5, 1), 0, "bitişik değilse sağ taraf seçilmemeli");
        let g = Mask::flood(&d, 7, 3, 0, 1, 10, false);
        assert_eq!(g.at(5, 1), 255);
        assert_eq!(g.at(3, 1), 0);
    }

    #[test]
    fn flood_tolerance() {
        let d = img(4, 1, |x, _| [(x * 10) as u8, 0, 0, 255]);
        assert_eq!(Mask::flood(&d, 4, 1, 0, 0, 0, true).data.iter().filter(|v| **v > 0).count(), 1);
        // tol 5 → toplam fark ≤ 20: piksel 0,1,2 (0,10,20)
        assert_eq!(Mask::flood(&d, 4, 1, 0, 0, 5, true).data.iter().filter(|v| **v > 0).count(), 3);
    }

    #[test]
    fn flood_out_of_range_is_empty() {
        let d = img(2, 2, |_, _| [1, 2, 3, 255]);
        assert!(Mask::flood(&d, 2, 2, 5, 5, 10, true).is_empty());
    }

    #[test]
    fn rect_and_modes() {
        let a = Mask::rect(10, 10, IRect::new(0, 0, 5, 5));
        let b = Mask::rect(10, 10, IRect::new(3, 3, 8, 8));
        let add = Mask::combine(Some(&a), b.clone(), SelMode::Add).unwrap();
        assert_eq!((add.at(1, 1), add.at(6, 6), add.at(9, 9)), (255, 255, 0));
        let sub = Mask::combine(Some(&a), b.clone(), SelMode::Sub).unwrap();
        assert_eq!((sub.at(1, 1), sub.at(4, 4)), (255, 0));
        let int = Mask::combine(Some(&a), b.clone(), SelMode::Intersect).unwrap();
        assert_eq!((int.at(1, 1), int.at(4, 4)), (0, 255));
        assert_eq!(Mask::combine(None, b, SelMode::Sub), None);
    }

    #[test]
    fn invert_bounds_ellipse_polygon() {
        let a = Mask::rect(10, 10, IRect::new(2, 3, 6, 8));
        assert_eq!(a.bounds(), Some(IRect::new(2, 3, 6, 8)));
        let inv = a.invert();
        assert_eq!((inv.at(0, 0), inv.at(3, 4)), (255, 0));
        let e = Mask::ellipse(20, 20, IRect::new(0, 0, 20, 20));
        assert!(e.at(10, 10) > 250 && e.at(0, 0) < 10);
        let p = Mask::polygon(20, 20, &[(2.0, 2.0), (18.0, 2.0), (10.0, 18.0)]);
        assert!(p.at(10, 5) > 250 && p.at(2, 17) == 0);
    }

    #[test]
    fn grow_and_feather() {
        let a = Mask::rect(30, 30, IRect::new(10, 10, 20, 20));
        let g = a.grow(3.0);
        assert!(g.at(8, 15) == 255 && g.at(2, 2) == 0);
        let big = Mask::rect(60, 60, IRect::new(10, 10, 50, 50));
        let s = big.grow(-3.0);
        assert!(s.at(30, 30) == 255 && s.at(10, 10) == 0 && s.at(11, 30) == 0);
        let f = a.feather(3.0);
        assert!(f.at(10, 15) > 0 && f.at(10, 15) < 255);
    }

    #[test]
    fn through_selection_blends() {
        let mut o = Pixmap::new(2, 1).unwrap();
        o.data_mut().copy_from_slice(&[0, 0, 0, 255, 0, 0, 0, 255]);
        let mut e = Pixmap::new(2, 1).unwrap();
        e.data_mut().copy_from_slice(&[200, 200, 200, 255, 200, 200, 200, 255]);
        let mut m = Mask::empty(2, 1);
        m.data = vec![255, 0];
        let r = through_sel(&o, &e, Some(&m));
        assert_eq!(&r.data()[0..4], &[200, 200, 200, 255]);
        assert_eq!(&r.data()[4..8], &[0, 0, 0, 255]);
    }
}
