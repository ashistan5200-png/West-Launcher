//! Minecraft skin dokusunun (64×64) yerleşimi: her vücut parçası bir kutu, kutunun altı yüzü dokuda sabit düzende durur.
//! (`src/components/skin-editor/layout.ts` karşılığı.) Ayna, parça gizleme ve seçim bu tabloyla çalışır.

pub const HEAD: u8 = 0;
pub const BODY: u8 = 1;
pub const R_ARM: u8 = 2;
pub const L_ARM: u8 = 3;
pub const R_LEG: u8 = 4;
pub const L_LEG: u8 = 5;
pub const PART_COUNT: usize = 6;

pub const INNER: u8 = 0;
pub const OUTER: u8 = 1;

/// Yüz sırası render3d::mesh ile aynı: üst, alt, sağ, ön, sol, arka
pub const FACES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SkinBox {
    pub part: u8,
    pub layer: u8,
    pub u: u32,
    pub v: u32,
    pub w: u32,
    pub h: u32,
    pub d: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}

impl Rect {
    pub fn contains(&self, x: u32, y: u32) -> bool {
        x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h
    }
    fn overlaps(&self, o: &Rect) -> bool {
        self.x < o.x + o.w && o.x < self.x + self.w && self.y < o.y + o.h && o.y < self.y + self.h
    }
}

pub fn mirror_part(p: u8) -> u8 {
    match p {
        R_ARM => L_ARM,
        L_ARM => R_ARM,
        R_LEG => L_LEG,
        L_LEG => R_LEG,
        x => x,
    }
}

pub fn boxes(slim: bool) -> [SkinBox; 12] {
    let a = if slim { 3 } else { 4 };
    let b = |part, layer, u, v, w, h, d| SkinBox { part, layer, u, v, w, h, d };
    [
        b(HEAD, INNER, 0, 0, 8, 8, 8),
        b(HEAD, OUTER, 32, 0, 8, 8, 8),
        b(BODY, INNER, 16, 16, 8, 12, 4),
        b(BODY, OUTER, 16, 32, 8, 12, 4),
        b(R_ARM, INNER, 40, 16, a, 12, 4),
        b(R_ARM, OUTER, 40, 32, a, 12, 4),
        b(L_ARM, INNER, 32, 48, a, 12, 4),
        b(L_ARM, OUTER, 48, 48, a, 12, 4),
        b(R_LEG, INNER, 0, 16, 4, 12, 4),
        b(R_LEG, OUTER, 0, 32, 4, 12, 4),
        b(L_LEG, INNER, 16, 48, 4, 12, 4),
        b(L_LEG, OUTER, 0, 48, 4, 12, 4),
    ]
}

/// Yüz dikdörtgenleri: [üst, alt, sağ, ön, sol, arka]
pub fn faces(b: &SkinBox) -> [Rect; FACES] {
    let (u, v, w, h, d) = (b.u, b.v, b.w, b.h, b.d);
    [
        Rect { x: u + d, y: v, w, h: d },
        Rect { x: u + d + w, y: v, w, h: d },
        Rect { x: u, y: v + d, w: d, h },
        Rect { x: u + d, y: v + d, w, h },
        Rect { x: u + d + w, y: v + d, w: d, h },
        Rect { x: u + 2 * d + w, y: v + d, w, h },
    ]
}

/// Pikselin hangi kutunun hangi yüzünde olduğu (boş alan = None)
pub fn locate(slim: bool, x: u32, y: u32) -> Option<(SkinBox, usize, Rect)> {
    for b in boxes(slim) {
        for (i, r) in faces(&b).iter().enumerate() {
            if r.contains(x, y) {
                return Some((b, i, *r));
            }
        }
    }
    None
}

/// Sol-sağ aynadaki karşılık piksel: kollar/bacaklar yer değiştirir, yan yüzler takas edilir, yatay ters çevrilir
pub fn mirror(slim: bool, x: u32, y: u32) -> Option<(u32, u32)> {
    let (b, face, rect) = locate(slim, x, y)?;
    let target = boxes(slim).into_iter().find(|t| t.part == mirror_part(b.part) && t.layer == b.layer)?;
    let face2 = match face {
        2 => 4,
        4 => 2,
        f => f,
    };
    let r = faces(&target)[face2];
    let (fx, fy) = (x - rect.x, y - rect.y);
    if fx >= r.w || fy >= r.h {
        return None;
    }
    Some((r.x + (r.w - 1 - fx), r.y + fy))
}

/// Gizlenen parça/katmanlar
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    pub parts: [bool; PART_COUNT],
    pub layers: [bool; 2],
}

impl Hidden {
    pub fn is_hidden(&self, part: u8, layer: u8) -> bool {
        self.parts[part as usize % PART_COUNT] || self.layers[layer as usize & 1]
    }
}

pub fn editable(slim: bool, x: u32, y: u32, hidden: &Hidden) -> bool {
    locate(slim, x, y).is_some_and(|(b, _, _)| !hidden.is_hidden(b.part, b.layer))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_faces_inside_texture_and_disjoint() {
        for slim in [false, true] {
            let mut rects = Vec::new();
            for b in boxes(slim) {
                for r in faces(&b) {
                    assert!(r.x + r.w <= 64 && r.y + r.h <= 64, "{b:?} {r:?} dışarıda");
                    rects.push((b, r));
                }
            }
            for i in 0..rects.len() {
                for j in i + 1..rects.len() {
                    assert!(!rects[i].1.overlaps(&rects[j].1), "çakışma: {:?} {:?}", rects[i], rects[j]);
                }
            }
        }
    }

    #[test]
    fn mirror_roundtrip() {
        for slim in [false, true] {
            for y in 0..64 {
                for x in 0..64 {
                    if let Some((mx, my)) = mirror(slim, x, y) {
                        assert_eq!(mirror(slim, mx, my), Some((x, y)), "({x},{y}) slim={slim}");
                    }
                }
            }
        }
    }

    #[test]
    fn locate_head_front() {
        let (b, face, r) = locate(false, 10, 10).unwrap();
        assert_eq!((b.part, b.layer, face), (HEAD, INNER, 3));
        assert_eq!(r, Rect { x: 8, y: 8, w: 8, h: 8 });
        assert!(locate(false, 63, 0).is_none() || locate(false, 63, 0).unwrap().0.layer == OUTER);
    }
}
