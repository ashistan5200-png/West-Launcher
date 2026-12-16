//! Skinler sayfası: arşiv, ön/arka manken önizlemesi (skin dokusundan), süzme

use slint::ComponentHandle as _;
use crate::i18n::{tr, trf};
use crate::{App, SegItem, SkinItem, Services};
use image::RgbaImage;
use slint::{Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::sync::Mutex;

#[derive(Clone)]
pub struct Skin {
    pub id: String,
    pub name: String,
    pub slim: bool,
    pub favorite: bool,
    pub used: bool,
    pub png: RgbaImage,
}

pub static SKINS: Mutex<Vec<Skin>> = Mutex::new(Vec::new());

fn to_image(img: &RgbaImage) -> Image {
    let mut buf = SharedPixelBuffer::<Rgba8Pixel>::new(img.width(), img.height());
    buf.make_mut_bytes().copy_from_slice(img.as_raw());
    Image::from_rgba8(buf)
}

fn blit(dst: &mut RgbaImage, src: &RgbaImage, sx: u32, sy: u32, w: u32, h: u32, dx: u32, dy: u32, flip: bool) {
    for y in 0..h {
        for x in 0..w {
            let (px, py) = (sx + if flip { w - 1 - x } else { x }, sy + y);
            if px >= src.width() || py >= src.height() {
                continue;
            }
            let p = *src.get_pixel(px, py);
            if p[3] == 0 {
                continue;
            }
            let (tx, ty) = (dx + x, dy + y);
            if tx < dst.width() && ty < dst.height() {
                dst.put_pixel(tx, ty, p);
            }
        }
    }
}

fn scale(img: &RgbaImage, k: u32) -> RgbaImage {
    image::imageops::resize(img, img.width() * k, img.height() * k, image::imageops::FilterType::Nearest)
}

/// Skin dokusundan ön ya da arka görünümlü düz manken (16×32 piksel → büyütülür)
pub fn mannequin(tex: &RgbaImage, slim: bool, back: bool, k: u32) -> Image {
    let old = tex.height() < 64; // 64×32 eski biçim: sol kol/bacak sağın aynası
    let aw: u32 = if slim { 3 } else { 4 };
    let mut c = RgbaImage::new(16, 32);
    // [taban, katman] x,y kaynakları: ön için (head 8,8) arka için (head 24,8) vb.
    let (hx, bx, rax, rlx) = if back { (24, 32, 52, 12) } else { (8, 20, 44, 4) };
    let by = if back { 20 } else { 20 };
    // kafa + şapka
    blit(&mut c, tex, hx, 8, 8, 8, 4, 0, false);
    blit(&mut c, tex, hx + 32, 8, 8, 8, 4, 0, false);
    // gövde + ceket
    blit(&mut c, tex, bx, by, 8, 12, 4, 8, false);
    if !old {
        blit(&mut c, tex, bx, by + 16, 8, 12, 4, 8, false);
    }
    // bacaklar
    let (lx, ly) = if old { (rlx, 20) } else { (if back { 28 } else { 20 }, 52) };
    blit(&mut c, tex, rlx, 20, 4, 12, 4, 20, false);
    if old { blit(&mut c, tex, rlx, 20, 4, 12, 8, 20, true) } else { blit(&mut c, tex, lx, ly, 4, 12, 8, 20, false) }
    if !old {
        blit(&mut c, tex, rlx, 36, 4, 12, 4, 20, false);
        blit(&mut c, tex, if back { 12 } else { 4 }, 52, 4, 12, 8, 20, false);
    }
    // kollar
    let (lax, lay) = if old { (rax, 20) } else { (if back { 44 } else { 36 }, 52) };
    blit(&mut c, tex, rax, 20, aw, 12, 4 - aw, 8, false);
    if old { blit(&mut c, tex, rax, 20, aw, 12, 12, 8, true) } else { blit(&mut c, tex, lax, lay, aw, 12, 12, 8, false) }
    if !old {
        blit(&mut c, tex, rax, 36, aw, 12, 4 - aw, 8, false);
        blit(&mut c, tex, if back { 60 } else { 52 }, 52, aw, 12, 12, 8, false);
    }
    to_image(&scale(&c, k))
}

pub fn head(tex: &RgbaImage, k: u32) -> Image {
    let mut c = RgbaImage::new(8, 8);
    blit(&mut c, tex, 8, 8, 8, 8, 0, 0, false);
    blit(&mut c, tex, 40, 8, 8, 8, 0, 0, false);
    to_image(&scale(&c, k))
}

pub fn decode(data_url: &str) -> Option<RgbaImage> {
    use base64::Engine;
    let b64 = data_url.split(',').nth(1)?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).ok()?;
    Some(image::load_from_memory(&bytes).ok()?.to_rgba8())
}

pub fn push(app: &App) {
    let skins = SKINS.lock().unwrap().clone();
    let q = app.get_skin_query().to_lowercase();
    let filter = app.get_skin_filter().to_string();
    let sel = app.get_skin_selected().to_string();
    let items: Vec<SkinItem> = skins
        .iter()
        .filter(|s| (filter == "all" || (filter == "fav" && s.favorite) || (filter == "used" && s.used)) && (q.is_empty() || s.name.to_lowercase().contains(&q)))
        .map(|s| SkinItem { id: s.id.clone().into(), name: s.name.clone().into(), slim: s.slim, favorite: s.favorite, head: head(&s.png, 8), front: Image::default(), back: Image::default() })
        .collect();
    app.set_skin_items(ModelRc::new(VecModel::from(items)));
    app.set_skin_filters(ModelRc::new(VecModel::from(vec![
        SegItem { key: "all".into(), label: tr("Tümü").into(), count: skins.len() as i32 },
        SegItem { key: "fav".into(), label: tr("Favoriler").into(), count: skins.iter().filter(|s| s.favorite).count() as i32 },
        SegItem { key: "used".into(), label: tr("Kullanılan").into(), count: skins.iter().filter(|s| s.used).count() as i32 },
    ])));
    app.set_skin_sub(if skins.is_empty() { tr("Arşivin boş").into() } else { trf("{0} skin arşivde", &[&skins.len()]).into() });
    let cur = skins.iter().find(|s| s.id == sel).or(skins.first());
    match cur {
        Some(s) => {
            app.set_skin_selected(s.id.clone().into());
            app.set_skin_name(s.name.clone().into());
            app.set_skin_slim(s.slim);
            app.set_skin_fav(s.favorite);
            app.set_skin_has(true);
            let back = app.get_skin_back();
            app.set_skin_preview(mannequin(&s.png, s.slim, back, 10));
        }
        None => {
            app.set_skin_has(false);
        }
    }
}

/// Önizleme için örnek skin dokusu
pub fn demo_skin(seed: u8) -> RgbaImage {
    let mut t = RgbaImage::new(64, 64);
    let col = |r: u8, g: u8, b: u8| image::Rgba([r, g, b, 255]);
    let skin = col(224, 172, 140);
    let shirt = col(60 + seed * 30, 120, 200 - seed * 25);
    let pants = col(50, 50, 120 + seed * 10);
    let fill = |t: &mut RgbaImage, x: u32, y: u32, w: u32, h: u32, c| {
        for yy in y..y + h {
            for xx in x..x + w {
                t.put_pixel(xx, yy, c);
            }
        }
    };
    fill(&mut t, 0, 8, 32, 8, skin); // kafa yanları
    fill(&mut t, 8, 8, 8, 8, skin);
    fill(&mut t, 8, 8, 8, 3, col(70, 45, 30)); // saç
    fill(&mut t, 10, 12, 1, 1, col(30, 30, 30));
    fill(&mut t, 13, 12, 1, 1, col(30, 30, 30));
    fill(&mut t, 16, 20, 24, 12, shirt);
    fill(&mut t, 0, 20, 16, 12, pants);
    fill(&mut t, 16, 52, 16, 12, pants);
    fill(&mut t, 40, 20, 16, 12, shirt);
    fill(&mut t, 32, 52, 16, 12, shirt);
    t
}

pub fn demo_list() -> Vec<Skin> {
    ["Kahraman", "Mavi Ceket", "Gece Gezgini", "Klasik Steve"]
        .iter()
        .enumerate()
        .map(|(i, n)| Skin { id: format!("s{i}"), name: (*n).into(), slim: i % 2 == 1, favorite: i == 0, used: i == 0, png: demo_skin(i as u8) })
        .collect()
}

pub fn wire(app: &App, svc: Option<Services>) {
    {
        let (weak, svc_u) = (app.as_weak(), svc.clone());
        app.on_skin_upload(move || {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc_u.clone()) {
                let w = a.as_weak();
                crate::ui_util::pick_file("Skin (PNG)", &["png"], move |f| {
                    if let (Some(a), Some(f)) = (w.upgrade(), f) {
                        h.import_skin(a.as_weak(), f.display().to_string());
                    }
                });
            }
        });
        if let Some(h) = &svc {
            h.load_skins(app.as_weak());
        }
    }
    {
        let (weak, svc) = (app.as_weak(), svc.clone());
        app.on_skin_import_player(move |name| {
            let (Some(a), name) = (weak.upgrade(), name.trim().to_string()) else { return };
            if name.is_empty() {
                return;
            }
            match &svc {
                Some(s) => {
                    crate::ui_util::toast(&a, "info", &trf("{0} için skin alınıyor…", &[&name]));
                    s.import_player_skin(a.as_weak(), name);
                }
                None => crate::ui_util::toast(&a, "info", &tr("Bu önizlemede kullanılamaz")),
            }
        });
    }
    {
        let (weak, svc) = (app.as_weak(), svc.clone());
        app.on_skin_apply(move || {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                a.set_skin_apply_msg(tr("Uygulanıyor…").into());
                h.apply_skin(a.as_weak(), a.get_skin_selected().to_string());
            }
        });
    }
    let weak = app.as_weak();
    app.on_skin_changed(move || {
        if let Some(a) = weak.upgrade() {
            push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_skin_select(move |id| {
        if let Some(a) = weak.upgrade() {
            a.set_skin_selected(id);
            push(&a);
        }
    });
    let (svc_fav, svc_slim, svc_del) = (svc.clone(), svc.clone(), svc);
    let weak = app.as_weak();
    app.on_skin_toggle_fav(move || {
        if let Some(a) = weak.upgrade() {
            let id = a.get_skin_selected().to_string();
            if let Some(s) = SKINS.lock().unwrap().iter_mut().find(|s| s.id == id) {
                s.favorite = !s.favorite;
                if let Some(h) = &svc_fav {
                    h.update_skin(s.id.clone(), None, Some(s.favorite));
                }
            }
            push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_skin_set_slim(move |v| {
        if let Some(a) = weak.upgrade() {
            let id = a.get_skin_selected().to_string();
            if let Some(s) = SKINS.lock().unwrap().iter_mut().find(|s| s.id == id) {
                s.slim = v;
                if let Some(h) = &svc_slim {
                    h.update_skin(s.id.clone(), Some(v), None);
                }
            }
            push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_skin_delete(move || {
        if let Some(a) = weak.upgrade() {
            let id = a.get_skin_selected().to_string();
            if id.is_empty() {
                return;
            }
            let name = SKINS.lock().unwrap().iter().find(|s| s.id == id).map(|s| s.name.clone()).unwrap_or_default();
            let (w, svc_del) = (a.as_weak(), svc_del.clone());
            crate::ui_util::confirm(&a, &tr("Skin silinsin mi?"), &crate::i18n::trf("\"{0}\" skin kütüphanesinden kalıcı olarak silinir.", &[&name]), &tr("Sil"), true, move |yes| {
                let Some(a) = w.upgrade() else { return };
                if !yes {
                    return;
                }
                if let Some(h) = &svc_del {
                    if let Err(e) = h.delete_skin(id.clone()) {
                        crate::ui_util::toast(&a, "error", &e);
                        return;
                    }
                }
                SKINS.lock().unwrap().retain(|s| s.id != id);
                a.set_skin_selected("".into());
                push(&a);
            });
        }
    });
}

pub fn demo(app: &App) {
    *SKINS.lock().unwrap() = demo_list();
    push(app);
}

pub fn shot(_app: &App, _overlay: &str) {}
