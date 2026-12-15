//! Services (home): öne çıkan modpack'ler, son oturum raporu ve FPS paketi. Paket I.

use super::Services;
use crate::App;
use west_core::content::{ContentHit, Kind, SearchQuery, Source};
use west_core::features::{FpsItem, PerfReport};

impl Services {
    /// Son oturum raporu (yalnızca diskten okur; arka plan iş parçacığında çağır)
    pub fn home_perf(&self, instance_id: &str) -> Option<PerfReport> {
        west_core::commands::features::perf_report(self.state, instance_id.to_string()).ok()
    }

    /// Modrinth'te en çok indirilen 4 modpack
    pub fn home_packs(&self, done: impl FnOnce(&App, Vec<ContentHit>) + Send + 'static) {
        self.arun(
            |state, _| async move {
                let q = SearchQuery {
                    kind: Some(Kind::Modpack),
                    sort: Some("downloads".into()),
                    limit: Some(4),
                    sources: Some(vec![Source::Modrinth]),
                    ..Default::default()
                };
                west_core::commands::content::search_content(state, q).await.map(|r| r.hits).unwrap_or_default()
            },
            done,
        );
    }

    pub fn home_fps_plan(&self, instance_id: String, done: impl FnOnce(&App, Result<Vec<FpsItem>, String>) + Send + 'static) {
        self.arun(
            move |state, _| async move { west_core::commands::features::fps_plan(state, instance_id).await.map_err(|e| e.to_string()) },
            done,
        );
    }

    /// Seçilen performans modlarını kurar; sonuç: kurulan dosya sayısı
    pub fn home_fps_install(&self, instance_id: String, slugs: Vec<String>, done: impl FnOnce(&App, Result<usize, String>) + Send + 'static) {
        self.arun(
            move |state, app| async move {
                west_core::commands::features::fps_install(app, state, instance_id, slugs).await.map(|r| r.installed.len()).map_err(|e| e.to_string())
            },
            done,
        );
    }
}
