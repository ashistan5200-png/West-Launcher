//! Geri al / yinele: her vuruş öncesinin tüm doku görüntüsü (64×64×4 = 16 KB)

use image::RgbaImage;

pub const MAX: usize = 50;

#[derive(Default)]
pub struct History {
    undo: Vec<RgbaImage>,
    redo: Vec<RgbaImage>,
}

impl History {
    /// Değişiklikten ÖNCEKİ hali kaydet
    pub fn push(&mut self, before: RgbaImage) {
        self.undo.push(before);
        if self.undo.len() > MAX {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: &RgbaImage) -> Option<RgbaImage> {
        let prev = self.undo.pop()?;
        self.redo.push(current.clone());
        Some(prev)
    }

    pub fn redo(&mut self, current: &RgbaImage) -> Option<RgbaImage> {
        let next = self.redo.pop()?;
        self.undo.push(current.clone());
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn img(v: u8) -> RgbaImage {
        RgbaImage::from_pixel(2, 2, Rgba([v, v, v, 255]))
    }

    #[test]
    fn undo_redo_restore() {
        let mut h = History::default();
        let mut cur = img(1);
        h.push(cur.clone());
        cur = img(2);
        h.push(cur.clone());
        cur = img(3);
        cur = h.undo(&cur).unwrap();
        assert_eq!(cur.get_pixel(0, 0)[0], 2);
        cur = h.undo(&cur).unwrap();
        assert_eq!(cur.get_pixel(0, 0)[0], 1);
        assert!(h.undo(&cur).is_none());
        cur = h.redo(&cur).unwrap();
        assert_eq!(cur.get_pixel(0, 0)[0], 2);
        h.push(cur.clone());
        assert!(!h.can_redo(), "yeni vuruş yinelemeyi temizler");
    }

    #[test]
    fn capped() {
        let mut h = History::default();
        for i in 0..80 {
            h.push(img(i));
        }
        assert_eq!(h.undo.len(), MAX);
    }
}
