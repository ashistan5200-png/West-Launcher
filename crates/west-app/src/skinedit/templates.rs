//! Yeni skin şablonları: Steve, Alex, Boş (kodla çizilir, dış dosya gerekmez)

use super::layout::{self, faces, Rect, BODY, HEAD, INNER, L_ARM, R_ARM};
use image::{Rgba, RgbaImage};

fn fill(img: &mut RgbaImage, r: Rect, c: [u8; 3]) {
    for y in r.y..r.y + r.h {
        for x in r.x..r.x + r.w {
            img.put_pixel(x, y, Rgba([c[0], c[1], c[2], 255]));
        }
    }
}

fn dot(img: &mut RgbaImage, r: Rect, dx: u32, dy: u32, c: [u8; 3]) {
    if dx < r.w && dy < r.h {
        img.put_pixel(r.x + dx, r.y + dy, Rgba([c[0], c[1], c[2], 255]));
    }
}

struct Palette {
    skin: [u8; 3],
    hair: [u8; 3],
    shirt: [u8; 3],
    pants: [u8; 3],
    shoes: [u8; 3],
    eye: [u8; 3],
}

fn paint(slim: bool, p: &Palette) -> RgbaImage {
    let mut img = RgbaImage::new(64, 64);
    let nose = [p.skin[0].saturating_sub(24), p.skin[1].saturating_sub(24), p.skin[2].saturating_sub(24)];
    let mouth = [p.skin[0].saturating_sub(70), p.skin[1].saturating_sub(64), p.skin[2].saturating_sub(56)];
    for b in layout::boxes(slim).into_iter().filter(|b| b.layer == INNER) {
        let f = faces(&b);
        match b.part {
            HEAD => {
                for r in f {
                    fill(&mut img, r, p.skin);
                }
                fill(&mut img, f[0], p.hair); // üst
                fill(&mut img, f[5], p.hair); // arka
                for side in [f[2], f[4]] {
                    fill(&mut img, Rect { x: side.x, y: side.y, w: side.w, h: 3 }, p.hair);
                }
                fill(&mut img, Rect { x: f[3].x, y: f[3].y, w: 8, h: 2 }, p.hair);
                for (dx, c) in [(0, p.hair), (7, p.hair)] {
                    dot(&mut img, f[3], dx, 2, c);
                }
                dot(&mut img, f[3], 1, 4, [255, 255, 255]);
                dot(&mut img, f[3], 2, 4, p.eye);
                dot(&mut img, f[3], 5, 4, p.eye);
                dot(&mut img, f[3], 6, 4, [255, 255, 255]);
                dot(&mut img, f[3], 3, 5, nose);
                dot(&mut img, f[3], 4, 5, nose);
                dot(&mut img, f[3], 3, 6, mouth);
                dot(&mut img, f[3], 4, 6, mouth);
            }
            BODY => {
                for r in f {
                    fill(&mut img, r, p.shirt);
                }
            }
            R_ARM | L_ARM => {
                for (i, r) in f.iter().enumerate() {
                    fill(&mut img, *r, p.skin);
                    if i == 0 {
                        fill(&mut img, *r, p.shirt);
                    } else if i != 1 {
                        fill(&mut img, Rect { x: r.x, y: r.y, w: r.w, h: 4 }, p.shirt);
                    }
                }
            }
            _ => {
                for (i, r) in f.iter().enumerate() {
                    fill(&mut img, *r, p.pants);
                    if i == 1 {
                        fill(&mut img, *r, p.shoes);
                    } else if i != 0 {
                        fill(&mut img, Rect { x: r.x, y: r.y + r.h - 2, w: r.w, h: 2 }, p.shoes);
                    }
                }
            }
        }
    }
    img
}

/// (doku, ince kol mu)
pub fn template(kind: &str) -> (RgbaImage, bool) {
    match kind {
        "alex" => (
            paint(true, &Palette { skin: [232, 178, 148], hair: [199, 111, 43], shirt: [90, 168, 74], pants: [107, 74, 47], shoes: [70, 60, 56], eye: [40, 120, 70] }),
            true,
        ),
        "blank" => (
            paint(false, &Palette { skin: [205, 205, 214], hair: [205, 205, 214], shirt: [205, 205, 214], pants: [205, 205, 214], shoes: [205, 205, 214], eye: [205, 205, 214] }),
            false,
        ),
        _ => (
            paint(false, &Palette { skin: [190, 138, 108], hair: [64, 43, 28], shirt: [0, 160, 170], pants: [60, 58, 140], shoes: [96, 96, 104], eye: [60, 70, 160] }),
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_fill_inner_layer_only() {
        for k in ["steve", "alex", "blank"] {
            let (img, slim) = template(k);
            assert_eq!(slim, k == "alex");
            // kafa ön yüzü dolu, dış katman boş
            assert_eq!(img.get_pixel(10, 10)[3], 255);
            assert_eq!(img.get_pixel(40, 8)[3], 0);
        }
    }
}
