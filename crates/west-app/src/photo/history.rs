//! Anlık görüntü tabanlı geri al / yinele (en çok 40 adım). Nesne `Clone` ucuz olmalı (belge `Arc` paylaşır).

pub const MAX_HISTORY: usize = 40;

#[derive(Clone)]
pub struct Item<T> {
    pub label: String,
    pub state: T,
}

#[derive(Clone)]
pub struct History<T: Clone> {
    pub items: Vec<Item<T>>,
    pub index: usize,
}

impl<T: Clone> History<T> {
    pub fn new(label: &str, initial: T) -> Self {
        Self { items: vec![Item { label: label.to_string(), state: initial }], index: 0 }
    }

    pub fn push(&mut self, label: &str, state: T) {
        self.items.truncate(self.index + 1);
        self.items.push(Item { label: label.to_string(), state });
        while self.items.len() > MAX_HISTORY {
            self.items.remove(0);
        }
        self.index = self.items.len() - 1;
    }

    /// Son adımın durumunu değiştirir (art arda gelen küçük düzenlemeleri tek adımda toplamak için)
    pub fn replace_last(&mut self, state: T) {
        if let Some(l) = self.items.last_mut() {
            l.state = state;
        }
    }

    pub fn last_label(&self) -> &str {
        self.items.last().map(|i| i.label.as_str()).unwrap_or("")
    }

    pub fn can_undo(&self) -> bool {
        self.index > 0
    }

    pub fn can_redo(&self) -> bool {
        self.index + 1 < self.items.len()
    }

    pub fn undo(&mut self) -> Option<T> {
        if !self.can_undo() {
            return None;
        }
        self.index -= 1;
        Some(self.items[self.index].state.clone())
    }

    pub fn redo(&mut self) -> Option<T> {
        if !self.can_redo() {
            return None;
        }
        self.index += 1;
        Some(self.items[self.index].state.clone())
    }

    pub fn jump(&mut self, i: usize) -> Option<T> {
        if i >= self.items.len() {
            return None;
        }
        self.index = i;
        Some(self.items[i].state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::photo::doc::{blank, Doc};
    use std::sync::Arc;

    #[test]
    fn undo_redo_basic() {
        let mut h = History::new("a", 0);
        h.push("b", 1);
        h.push("c", 2);
        assert_eq!(h.undo(), Some(1));
        assert_eq!(h.undo(), Some(0));
        assert_eq!(h.undo(), None);
        assert_eq!(h.redo(), Some(1));
        h.push("d", 9); // yinele dalı silinir
        assert!(!h.can_redo());
        assert_eq!(h.items.len(), 3);
    }

    #[test]
    fn capped_at_max() {
        let mut h = History::new("0", 0usize);
        for i in 1..100 {
            h.push("x", i);
        }
        assert_eq!(h.items.len(), MAX_HISTORY);
        assert_eq!(h.items[h.index].state, 99);
    }

    #[test]
    fn undo_restores_pixels_and_shares_layers() {
        let mut doc = Doc::from_pixmap(blank(4, 4), "bg");
        doc.new_layer("üst");
        let mut h = History::new("açıldı", doc.clone());
        // arka planı boya
        Arc::make_mut(&mut doc.layers[0].pix).data_mut()[0..4].copy_from_slice(&[255, 0, 0, 255]);
        h.push("boya", doc.clone());
        // değişmeyen katman paylaşılır
        assert!(Arc::ptr_eq(&h.items[0].state.layers[1].pix, &h.items[1].state.layers[1].pix));
        assert!(!Arc::ptr_eq(&h.items[0].state.layers[0].pix, &h.items[1].state.layers[0].pix));
        let back = h.undo().unwrap();
        assert_eq!(&back.layers[0].pix.data()[0..4], &[0, 0, 0, 0]);
        let fwd = h.redo().unwrap();
        assert_eq!(&fwd.layers[0].pix.data()[0..4], &[255, 0, 0, 255]);
    }
}
