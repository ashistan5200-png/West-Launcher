//! Haberler > "Yeni bloklar ve sesler": iki Minecraft sürümünün resmi dosyaları karşılaştırılır; yeni dokular küçük resim
//! olarak listelenir (tıklayınca PNG kaydedilir), yeni sesler .ogg olarak kaydedilebilir.

use crate::i18n::tr;
use crate::{App, NewsAssetsState, Services, SoundItem, TexTile};
use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use west_core::news::AssetDiff;

/// En çok bu kadar doku küçük resmi çizilir (liste daha uzunsa süzgeçle daraltılır)
pub const MAX_TILES: usize = 160;

#[derive(Default)]
struct St {
    versions: Vec<String>,
    diff: Option<AssetDiff>,
    svc: Option<Services>,
}

thread_local! {
    static ST: RefCell<St> = RefCell::new(St::default());
}

static GEN: AtomicU64 = AtomicU64::new(0);

fn size(n: u64) -> String {
    if n >= 1_048_576 { format!("{:.1} MB", n as f64 / 1_048_576.0) } else { format!("{} KB", n.div_ceil(1024)) }
}

/// Süzgece uyan dokular (ad ya da kategori)
pub fn filter_textures<'a>(d: &'a AssetDiff, q: &str) -> Vec<&'a west_core::news::NewTexture> {
    let q = q.trim().to_lowercase();
    d.textures.iter().filter(|t| q.is_empty() || t.name.to_lowercase().contains(&q) || t.category.to_lowercase().contains(&q)).collect()
}

pub fn filter_sounds<'a>(d: &'a AssetDiff, q: &str) -> Vec<&'a west_core::news::NewSound> {
    let q = q.trim().to_lowercase();
    d.sounds.iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q) || s.group.to_lowercase().contains(&q)).collect()
}

fn render(app: &App) {
    let g = app.global::<NewsAssetsState>();
    let q = g.get_query().to_string();
    let my = GEN.fetch_add(1, SeqCst) + 1;
    let Some((diff, svc)) = ST.with(|s| {
        let s = s.borrow();
        s.diff.clone().zip(s.svc.clone())
    }) else {
        g.set_textures(ModelRc::new(VecModel::from(Vec::<TexTile>::new())));
        g.set_sounds(ModelRc::new(VecModel::from(Vec::<SoundItem>::new())));
        g.set_summary("".into());
        return;
    };
    let tex = filter_textures(&diff, &q);
    let snd = filter_sounds(&diff, &q);
    g.set_summary(format!("{} · {} → {}", tex.len(), diff.base, diff.version).into());
    let tiles: Vec<TexTile> = tex.iter().take(MAX_TILES).map(|t| TexTile { name: t.name.clone().into(), category: t.category.clone().into(), path: t.path.clone().into(), img: Default::default(), loaded: false }).collect();
    let paths: Vec<String> = tiles.iter().map(|t| t.path.to_string()).collect();
    g.set_textures(ModelRc::new(VecModel::from(tiles)));
    g.set_sounds(ModelRc::new(VecModel::from(snd.iter().map(|s| SoundItem { name: s.name.clone().into(), group: s.group.clone().into(), hash: s.hash.clone().into(), size: size(s.size).into() }).collect::<Vec<_>>())));
    // küçük resimleri arka planda, 16'şar 16'şar yükle
    svc.news_thumbs(diff.version.clone(), paths, move |a, start, imgs| {
        if GEN.load(SeqCst) != my {
            return false;
        }
        let m = a.global::<NewsAssetsState>().get_textures();
        for (i, img) in imgs.into_iter().enumerate() {
            if let (Some(mut row), Some(img)) = (m.row_data(start + i), img) {
                row.img = crate::ui_util::to_image(&img);
                row.loaded = true;
                m.set_row_data(start + i, row);
            }
        }
        true
    });
}

fn pick_version(app: &App, base: bool) {
    let versions = ST.with(|s| s.borrow().versions.clone());
    if versions.is_empty() {
        crate::ui_util::toast(app, "info", &tr("Yükleniyor…"));
        return;
    }
    let weak = app.as_weak();
    crate::instance_ops::open_pick_loading(app, &tr(if base { "şununla karşılaştır" } else { "Sürüm" }), move |_a, key| {
        let Some(a) = weak.upgrade() else { return };
        let g = a.global::<NewsAssetsState>();
        let key = if key == "auto" { String::new() } else { key };
        if base {
            g.set_base(key.into());
        } else {
            g.set_version(key.into());
            g.set_base("".into());
        }
        ST.with(|s| s.borrow_mut().diff = None);
        g.set_msg("".into());
        render(&a);
    });
    let mut items: Vec<crate::instance_ops::Pick> = Vec::new();
    if base {
        items.push(crate::instance_ops::Pick { key: "auto".into(), label: tr("Önceki sürüm (otomatik)"), sub: String::new() });
    }
    items.extend(versions.into_iter().map(|v| crate::instance_ops::Pick { key: v.clone(), label: v, sub: String::new() }));
    crate::instance_ops::fill_pick(app, items);
}

pub fn wire(app: &App, svc: Option<Services>) {
    ST.with(|s| s.borrow_mut().svc = svc.clone());
    let g = app.global::<NewsAssetsState>();
    let weak = app.as_weak();
    g.on_opened({
        let (weak, svc) = (weak.clone(), svc.clone());
        move || {
            let (Some(a), Some(sv)) = (weak.upgrade(), svc.as_ref()) else { return };
            if ST.with(|s| s.borrow().versions.is_empty()) {
                sv.news_versions(|a, list| {
                    let first = list.iter().find(|(_, rel)| *rel).or(list.first()).map(|(v, _)| v.clone()).unwrap_or_default();
                    ST.with(|s| s.borrow_mut().versions = list.into_iter().map(|(v, _)| v).collect());
                    let g = a.global::<NewsAssetsState>();
                    if g.get_version().is_empty() {
                        g.set_version(first.into());
                    }
                });
            }
            let _ = a;
        }
    });
    g.on_pick_version({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                pick_version(&a, false);
            }
        }
    });
    g.on_pick_base({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                pick_version(&a, true);
            }
        }
    });
    g.on_filter_edited({
        let weak = weak.clone();
        move || {
            if let Some(a) = weak.upgrade() {
                render(&a);
            }
        }
    });
    g.on_run({
        let (weak, svc) = (weak.clone(), svc.clone());
        move || {
            let (Some(a), Some(sv)) = (weak.upgrade(), svc.as_ref()) else { return };
            let g = a.global::<NewsAssetsState>();
            g.set_busy(true);
            g.set_msg("".into());
            let base = g.get_base().to_string();
            sv.news_diff(g.get_version().to_string(), if base.is_empty() { None } else { Some(base) }, |a, r| {
                let g = a.global::<NewsAssetsState>();
                g.set_busy(false);
                match r {
                    Ok(d) => {
                        if g.get_base().is_empty() {
                            g.set_base(d.base.clone().into());
                        }
                        ST.with(|s| s.borrow_mut().diff = Some(d));
                        render(a);
                    }
                    Err(e) => g.set_msg(e.into()),
                }
            });
        }
    });
    g.on_save_texture({
        let (weak, svc) = (weak.clone(), svc.clone());
        move |path| {
            let (Some(_a), Some(sv)) = (weak.upgrade(), svc.clone()) else { return };
            let Some(version) = ST.with(|s| s.borrow().diff.as_ref().map(|d| d.version.clone())) else { return };
            let name = path.rsplit('/').next().unwrap_or("doku.png").to_string();
            crate::ui_util::save_file(&name, "PNG", &["png"], move |dest| {
                if let Some(d) = dest {
                    sv.news_export(d.display().to_string(), Some(version), Some(path.to_string()), None);
                }
            });
        }
    });
    g.on_save_sound({
        let (weak, svc) = (weak.clone(), svc.clone());
        move |hash| {
            let (Some(_a), Some(sv)) = (weak.upgrade(), svc.clone()) else { return };
            let name = ST
                .with(|s| s.borrow().diff.as_ref().and_then(|d| d.sounds.iter().find(|x| x.hash == hash.as_str()).map(|x| x.name.clone())))
                .map(|n| format!("{n}.ogg"))
                .unwrap_or_else(|| "ses.ogg".into());
            crate::ui_util::save_file(&name, "OGG", &["ogg"], move |dest| {
                if let Some(d) = dest {
                    sv.news_export(d.display().to_string(), None, None, Some(hash.to_string()));
                }
            });
        }
    });
}

/// Örnek veri (önizleme)
pub fn demo(app: &App) {
    let g = app.global::<NewsAssetsState>();
    g.set_version("26.2".into());
    g.set_base("1.21.11".into());
    g.set_summary("3 · 1.21.11 → 26.2".into());
    let t = |n: &str, c: &str| TexTile { name: n.into(), category: c.into(), path: "".into(), img: Default::default(), loaded: false };
    g.set_textures(ModelRc::new(VecModel::from(vec![t("copper_bulb", "block"), t("resin_clump", "item"), t("creaking_heart", "block")])));
    g.set_sounds(ModelRc::new(VecModel::from(vec![SoundItem { name: "turn_on1".into(), group: "block/copper_bulb".into(), hash: "x".into(), size: "12 KB".into() }])));
}

#[cfg(test)]
mod tests {
    use super::*;
    use west_core::news::{NewSound, NewTexture};

    fn diff() -> AssetDiff {
        AssetDiff {
            version: "26.2".into(),
            base: "1.21.11".into(),
            textures: vec![
                NewTexture { path: "a".into(), name: "copper_bulb".into(), category: "block".into() },
                NewTexture { path: "b".into(), name: "resin_clump".into(), category: "item".into() },
            ],
            sounds: vec![NewSound { path: "s".into(), name: "turn_on1".into(), group: "block/copper_bulb".into(), hash: "h".into(), size: 2048 }],
        }
    }

    #[test]
    fn filters_match_name_and_category() {
        let d = diff();
        assert_eq!(filter_textures(&d, "").len(), 2);
        assert_eq!(filter_textures(&d, "ITEM").len(), 1);
        assert_eq!(filter_textures(&d, "bulb").len(), 1);
        assert_eq!(filter_sounds(&d, "copper").len(), 1);
        assert_eq!(filter_sounds(&d, "zzz").len(), 0);
        assert_eq!(size(2048), "2 KB");
    }
}
