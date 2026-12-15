//! Services (content)

use super::Services;

impl Services {
    /// Keşfet araması: sonuçlar gelince arayüze yazılır; eski istekler yok sayılır
    pub fn browse(&self, q: west_core::content::SearchQuery) {
        use std::sync::atomic::{AtomicU64, Ordering};
        static GEN: AtomicU64 = AtomicU64::new(0);
        let my = GEN.fetch_add(1, Ordering::SeqCst) + 1;
        let (state, ui) = (self.state, self.ui.clone());
        let _ = ui.upgrade_in_event_loop(|a| a.set_br_loading(true));
        self.rt.spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(350)).await;
            if GEN.load(Ordering::SeqCst) != my {
                return;
            }
            let r = west_core::commands::content::search_content(state, q).await;
            if GEN.load(Ordering::SeqCst) != my {
                return;
            }
            let _ = ui.upgrade_in_event_loop(move |a| match r {
                Ok(res) => crate::browse::show(&a, &res.hits, res.total, None),
                Err(e) => crate::browse::show(&a, &[], 0, Some(e.to_string())),
            });
        });
    }
}
