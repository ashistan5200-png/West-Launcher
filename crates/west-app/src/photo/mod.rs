//! WestPhoto: katmanlı resim düzenleyici ve basit ekran görüntüsü düzenleyicisi (Paket E).
//! Motor: `doc` (katmanlar, karışım), `select`, `tools`, `fx`, `text`, `history`; ekran: `render`.
//! Arayüz: `ui/overlays/photo.slint` (`PhotoState`). Hizmetler: `svc/photo.rs`.

pub mod doc;
pub mod fx;
pub mod history;
pub mod render;
pub mod select;
pub mod text;
pub mod tools;

use crate::i18n::{tr, trf};
use crate::{App, PhotoLayerRow, PhotoOpRow, PhotoParam, PhotoState, PhotoToolRow, Services};
use doc::{Blend, Doc, Effects, IRect, Outline, Shadow, Glow};
use history::History;
use render::{Ov, ViewParams};
use select::{Mask, SelMode};
use slint::{Color, ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;
use text::TextData;
use tiny_skia::Pixmap;
use tools::{Brush, Fx, GradKind, ShapeKind, Stroke};

const S_LAYERS: u32 = 1;
const S_HIST: u32 = 2;
const S_COLOR: u32 = 4;
const S_OPTS: u32 = 8;
const S_SEL: u32 = 16;
const S_TOOLS: u32 = 32;
const S_ADJ: u32 = 64;
const S_TEXT: u32 = 128;
const S_ALL: u32 = 255;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tool {
    Move,
    Marquee,
    Lasso,
    Wand,
    Crop,
    Picker,
    Brush,
    Eraser,
    Stamp,
    Heal,
    Tone,
    Focus,
    Gradient,
    Bucket,
    Text,
    Shape,
    Hand,
    Zoom,
    // basit mod
    Draw,
    Arrow,
    Rect,
    Blur,
    Adjust,
}

impl Tool {
    fn key(self) -> &'static str {
        match self {
            Tool::Move => "move",
            Tool::Marquee => "marquee",
            Tool::Lasso => "lasso",
            Tool::Wand => "wand",
            Tool::Crop => "crop",
            Tool::Picker => "picker",
            Tool::Brush => "brush",
            Tool::Eraser => "eraser",
            Tool::Stamp => "stamp",
            Tool::Heal => "heal",
            Tool::Tone => "tone",
            Tool::Focus => "focus",
            Tool::Gradient => "gradient",
            Tool::Bucket => "bucket",
            Tool::Text => "text",
            Tool::Shape => "shape",
            Tool::Hand => "hand",
            Tool::Zoom => "zoom",
            Tool::Draw => "draw",
            Tool::Arrow => "arrow",
            Tool::Rect => "rect",
            Tool::Blur => "blur",
            Tool::Adjust => "adjust",
        }
    }

    fn from_key(k: &str) -> Option<Tool> {
        [Tool::Move, Tool::Marquee, Tool::Lasso, Tool::Wand, Tool::Crop, Tool::Picker, Tool::Brush, Tool::Eraser, Tool::Stamp, Tool::Heal, Tool::Tone, Tool::Focus, Tool::Gradient, Tool::Bucket, Tool::Text, Tool::Shape, Tool::Hand, Tool::Zoom, Tool::Draw, Tool::Arrow, Tool::Rect, Tool::Blur, Tool::Adjust]
            .into_iter()
            .find(|t| t.key() == k)
    }

    fn hint(self) -> String {
        match self {
            Tool::Move => tr("Sürükle: katmanı taşı  ·  Ok tuşları: 1 px, Shift: 10 px"),
            Tool::Marquee => tr("Sürükle: seç  ·  Shift: ekle  ·  Alt: çıkar  ·  Tek tık: seçimi kaldır"),
            Tool::Lasso => tr("Serbest çizerek seç  ·  Shift: ekle  ·  Alt: çıkar"),
            Tool::Wand => tr("Tıkla: benzer renkleri seç  ·  Shift: ekle  ·  Alt: çıkar"),
            Tool::Crop => tr("Sürükleyerek kırpma alanını seç, Enter ile uygula"),
            Tool::Picker => tr("Tık: ön plan  ·  Alt+tık: arka plan"),
            Tool::Stamp => tr("Alt+tık: kaynağı seç, sonra boyayarak kopyala"),
            Tool::Heal => tr("Alt+tık: kaynağı seç, sonra lekenin üstünü boya"),
            Tool::Tone => tr("Boyayarak açıkla ya da karart"),
            Tool::Focus => tr("Boyayarak bulanıklaştır ya da keskinleştir"),
            Tool::Text => tr("Tıkla: yeni yazı  ·  var olan yazıya tıkla: seç, sürükle: taşı"),
            Tool::Hand => tr("Sürükle: görünümü kaydır"),
            Tool::Zoom => tr("Tık: yakınlaştır  ·  Alt+tık: uzaklaştır"),
            Tool::Draw => tr("Görüntü üzerinde sürükleyerek çiz"),
            Tool::Arrow => tr("Sürükleyerek ok çiz"),
            Tool::Rect => tr("Sürükleyerek kutu çiz"),
            Tool::Blur => tr("Gizlemek istediğin alanı sürükleyerek seç"),
            _ => String::new(),
        }
    }
}

struct Opts {
    size: f32,
    hardness: f32,
    opacity: f32,
    tol: u32,
    contiguous: bool,
    ellipse: bool,
    shape: ShapeKind,
    shape_fill: bool,
    shape_stroke: bool,
    radial: bool,
    fade: bool,
    aspect: Option<f32>,
    /// koyulaştır (açıklamak yerine)
    burn: bool,
    /// keskinleştir (bulanıklaştırmak yerine)
    sharpen: bool,
}

enum Drag {
    Pan { last: (f32, f32) },
    Brush { stroke: Box<Stroke>, orig: Arc<Pixmap>, layer: usize },
    MaskBrush { stroke: Box<Stroke>, orig: Arc<Mask>, layer: usize, value: u8 },
    Marquee { a: (f32, f32), b: (f32, f32), mode: SelMode },
    Lasso { pts: Vec<(f32, f32)>, mode: SelMode },
    Crop { a: (f32, f32) },
    Gradient { a: (f32, f32), b: (f32, f32), orig: Arc<Pixmap>, layer: usize },
    Shape { a: (f32, f32), b: (f32, f32), orig: Arc<Pixmap>, layer: usize, shift: bool },
    Move { a: (f32, f32), b: (f32, f32), orig: Arc<Pixmap>, layer: usize },
    TextMove { a: (f32, f32), b: (f32, f32), orig: (f32, f32), layer: usize },
    BlurRect { a: (f32, f32), b: (f32, f32) },
}

struct Adjust {
    op: usize,
    vals: Vec<f32>,
    layer: usize,
    src: Arc<Pixmap>,
    gen: u32,
    running: bool,
    again: bool,
    /// önizleme küçültülmüş kopyada hesaplandı; uygularken tam boyutla yeniden hesaplanır
    scaled: bool,
}

struct Editor {
    doc: Doc,
    hist: History<Doc>,
    source: String,
    name: String,
    pro: bool,
    comp: Vec<u8>,
    comp_dirty: IRect,
    view_dirty: bool,
    ovr: Option<(usize, Pixmap)>,
    scale: f32,
    off: (f32, f32),
    view: (f32, f32),
    sf: f32,
    fitted: bool,
    tool: Tool,
    fg: [u8; 3],
    bg: [u8; 3],
    editing_bg: bool,
    hsv: (f32, f32, f32),
    opts: Opts,
    drag: Option<Drag>,
    hover: Option<(f32, f32)>,
    crop: Option<IRect>,
    adjust: Option<Adjust>,
    /// klon/iyileştirme kaynağı (belge koordinatı)
    clone_src: Option<(f32, f32)>,
    /// Boşluk basılıyken sürükleme kaydırır
    space: bool,
    /// etkin katmanın maskesi düzenleniyor
    edit_mask: bool,
    dirty: bool,
    busy: bool,
    last_doc_id: u32,
}

thread_local! {
    static ED: RefCell<Option<Editor>> = const { RefCell::new(None) };
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
    static TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    /// Açılması beklenen dosya: gecikmeli ya da eski bir yükleme sonucu yeni açılanı ezmesin
    static WANT: RefCell<Option<String>> = const { RefCell::new(None) };
}

fn with_ed<R>(f: impl FnOnce(&mut Editor) -> R) -> Option<R> {
    ED.with(|e| e.try_borrow_mut().ok().and_then(|mut e| e.as_mut().map(f)))
}

fn svc() -> Option<Services> {
    SVC.with(|s| s.borrow().clone())
}

/// "Photoshop modu (WestPhoto)" tercihi (Ayarlar da kullanabilir)
pub fn pro_enabled() -> bool {
    crate::prefs::get::<bool>("photo.pro").unwrap_or(false)
}

pub fn set_pro_enabled(on: bool) {
    crate::prefs::set("photo.pro", &on);
}

fn hex_of(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn parse_hex(s: &str) -> Option<[u8; 3]> {
    let t = s.trim().trim_start_matches('#');
    if t.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(t, 16).ok()?;
    Some([(n >> 16) as u8, (n >> 8) as u8, n as u8])
}

fn col(c: [u8; 3]) -> Color {
    Color::from_rgb_u8(c[0], c[1], c[2])
}

fn straight_at(comp: &[u8], w: u32, x: i32, y: i32) -> [u8; 4] {
    let o = ((y as u32 * w + x as u32) * 4) as usize;
    let a = comp[o + 3] as u32;
    if a == 0 {
        return [0, 0, 0, 0];
    }
    let up = |v: u8| ((v as u32 * 255 + a / 2) / a).min(255) as u8;
    [up(comp[o]), up(comp[o + 1]), up(comp[o + 2]), a as u8]
}

/// PNG ya da JPEG baytları (JPEG'de saydam alan beyaza yaslanır)
pub fn encode(doc: &Doc, jpg: bool) -> Result<Vec<u8>, String> {
    let mut px = doc.flatten_straight();
    let mut out = Vec::new();
    if jpg {
        let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| {
            let a = p[3] as u32;
            [0, 1, 2].map(|i| ((p[i] as u32 * a + 255 * (255 - a)) / 255) as u8)
        }).collect();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 92).encode(&rgb, doc.w, doc.h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
    } else {
        // tamamen opak ise alfa kanalını at
        let opaque = px.chunks_exact(4).all(|p| p[3] == 255);
        let enc = image::codecs::png::PngEncoder::new_with_quality(&mut out, image::codecs::png::CompressionType::Fast, image::codecs::png::FilterType::Sub);
        use image::ImageEncoder;
        if opaque {
            let rgb: Vec<u8> = px.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]).collect();
            enc.write_image(&rgb, doc.w, doc.h, image::ExtendedColorType::Rgb8).map_err(|e| e.to_string())?;
        } else {
            enc.write_image(&std::mem::take(&mut px), doc.w, doc.h, image::ExtendedColorType::Rgba8).map_err(|e| e.to_string())?;
        }
    }
    Ok(out)
}

fn mode_of(mods: i32) -> SelMode {
    match (mods & 2 != 0, mods & 1 != 0) {
        (true, true) => SelMode::Intersect,
        (true, false) => SelMode::Add,
        (false, true) => SelMode::Sub,
        _ => SelMode::New,
    }
}

impl Editor {
    fn new(doc: Doc, name: &str, source: &str, pro: bool) -> Self {
        let (w, h) = (doc.w, doc.h);
        let fg = [255, 138, 76];
        let hist = History::new(&tr("Açıldı"), doc.clone());
        Self {
            hist,
            comp: vec![0; (w * h * 4) as usize],
            comp_dirty: IRect::new(0, 0, w as i32, h as i32),
            view_dirty: true,
            ovr: None,
            doc,
            source: source.to_string(),
            name: name.to_string(),
            pro,
            scale: 1.0,
            off: (0.0, 0.0),
            view: (1184.0, 808.0),
            sf: 1.0,
            fitted: true,
            tool: if pro { Tool::Brush } else { Tool::Draw },
            fg,
            bg: [0, 0, 0],
            editing_bg: false,
            hsv: crate::skinedit::rgb_to_hsv(fg[0], fg[1], fg[2]),
            opts: Opts { size: if pro { 24.0 } else { 8.0 }, hardness: 0.8, opacity: 1.0, tol: 32, contiguous: true, ellipse: false, shape: ShapeKind::Rect, shape_fill: true, shape_stroke: false, radial: false, fade: false, aspect: None, burn: false, sharpen: false },
            drag: None,
            hover: None,
            crop: None,
            adjust: None,
            clone_src: None,
            space: false,
            edit_mask: false,
            dirty: false,
            busy: false,
            last_doc_id: 0,
        }
    }

    fn vp(&self) -> ViewParams {
        ViewParams { w: (self.view.0 * self.sf).round().max(1.0) as u32, h: (self.view.1 * self.sf).round().max(1.0) as u32, sf: self.sf, scale: self.scale, off: self.off }
    }

    fn dirty_all(&mut self) {
        self.comp_dirty = IRect::new(0, 0, self.doc.w as i32, self.doc.h as i32);
        self.view_dirty = true;
    }

    fn dirty_rect(&mut self, r: IRect) {
        self.comp_dirty = self.comp_dirty.union(&r.pad(1));
        self.view_dirty = true;
    }

    fn fit(&mut self) {
        let (dw, dh) = (self.doc.w as f32, self.doc.h as f32);
        self.scale = (self.view.0 / dw).min(self.view.1 / dh).mul_add(0.94, 0.0).clamp(0.02, 2.0);
        self.off = ((self.view.0 - dw * self.scale) / 2.0, (self.view.1 - dh * self.scale) / 2.0);
        self.fitted = true;
        self.view_dirty = true;
    }

    fn zoom_at(&mut self, factor: f32, sx: f32, sy: f32) {
        let (dx, dy) = ((sx - self.off.0) / self.scale, (sy - self.off.1) / self.scale);
        self.scale = (self.scale * factor).clamp(0.02, 32.0);
        self.off = (sx - dx * self.scale, sy - dy * self.scale);
        self.fitted = false;
        self.view_dirty = true;
    }

    fn zoom_text(&self) -> String {
        format!("{}%", (self.scale * 100.0).round())
    }

    fn set_doc(&mut self, d: Doc) {
        let resized = d.w != self.doc.w || d.h != self.doc.h;
        self.doc = d;
        if resized {
            self.comp = vec![0; (self.doc.w * self.doc.h * 4) as usize];
            self.fit();
        }
        self.ovr = None;
        self.adjust = None;
        self.drag = None;
        self.crop = None;
        self.dirty_all();
    }

    fn commit(&mut self, label: &str) -> u32 {
        self.hist.push(label, self.doc.clone());
        self.dirty = true;
        S_LAYERS | S_HIST | S_SEL
    }

    /// Aynı etiketli art arda düzenlemeleri tek geçmiş adımında toplar
    fn commit_merged(&mut self, label: &str) -> u32 {
        if self.hist.index + 1 == self.hist.items.len() && self.hist.last_label() == label && self.hist.index > 0 {
            self.hist.replace_last(self.doc.clone());
            self.dirty = true;
            S_LAYERS | S_SEL
        } else {
            self.commit(label)
        }
    }

    fn set_color(&mut self, c: [u8; 3]) {
        if self.editing_bg {
            self.bg = c;
        } else {
            self.fg = c;
        }
        self.hsv = crate::skinedit::rgb_to_hsv(c[0], c[1], c[2]);
    }

    fn cur_color(&self) -> [u8; 3] {
        if self.editing_bg {
            self.bg
        } else {
            self.fg
        }
    }

    fn rasterize(&mut self, li: usize) {
        self.doc.layers[li].text = None;
    }

    fn brush(&self, erase: bool) -> Brush {
        let simple = !self.pro;
        Brush { size: self.opts.size, hardness: if simple { 1.0 } else { self.opts.hardness }, opacity: if simple { 1.0 } else { self.opts.opacity }, color: self.fg, erase, fx: Fx::Paint }
    }

    fn bump_comp(&mut self) {
        self.dirty_all();
    }

    fn sel_arc(&self) -> Option<Arc<Mask>> {
        self.doc.sel.clone()
    }

    fn set_sel(&mut self, m: Option<Mask>) {
        self.doc.sel = m.filter(|m| !m.is_empty()).map(Arc::new);
        self.view_dirty = true;
    }

    fn aspect_of(key: &str) -> Option<f32> {
        match key {
            "16:9" => Some(16.0 / 9.0),
            "4:3" => Some(4.0 / 3.0),
            "1:1" => Some(1.0),
            "9:16" => Some(9.0 / 16.0),
            _ => None,
        }
    }

    // ───────────── işaretçi ─────────────

    fn pointer(&mut self, x: f32, y: f32, kind: i32, button: i32, mods: i32) -> u32 {
        let (dx, dy) = self.vp().to_doc(x, y);
        self.hover = Some((dx, dy));
        match kind {
            0 => {
                if self.drag.is_some() {
                    return 0;
                }
                if button == 2 || self.tool == Tool::Hand || self.space {
                    self.drag = Some(Drag::Pan { last: (x, y) });
                    return 0;
                }
                if button != 0 {
                    return 0;
                }
                self.begin((dx, dy), mods)
            }
            1 => {
                if let Some(Drag::Pan { last }) = &mut self.drag {
                    self.off = (self.off.0 + x - last.0, self.off.1 + y - last.1);
                    *last = (x, y);
                    self.fitted = false;
                    self.view_dirty = true;
                    return 0;
                }
                self.moved((dx, dy))
            }
            _ => {
                if matches!(self.drag, Some(Drag::Pan { .. })) {
                    self.drag = None;
                    return 0;
                }
                self.finish((dx, dy))
            }
        }
    }

    fn begin(&mut self, p: (f32, f32), mods: i32) -> u32 {
        let (w, h) = (self.doc.w, self.doc.h);
        let li = self.doc.active;
        match self.tool {
            Tool::Hand | Tool::Adjust => {}
            Tool::Zoom => {
                let f = if mods & 1 != 0 { 1.0 / 1.5 } else { 1.5 };
                let (sx, sy) = self.vp().to_view(p.0, p.1);
                self.zoom_at(f, sx, sy);
            }
            Tool::Picker => {
                let (ix, iy) = (p.0.floor() as i32, p.1.floor() as i32);
                if ix >= 0 && iy >= 0 && ix < w as i32 && iy < h as i32 {
                    let c = straight_at(&self.comp, w, ix, iy);
                    if c[3] > 0 {
                        let rgb = [c[0], c[1], c[2]];
                        if mods & 1 != 0 {
                            self.bg = rgb;
                        } else {
                            self.fg = rgb;
                        }
                        self.hsv = crate::skinedit::rgb_to_hsv(rgb[0], rgb[1], rgb[2]);
                        return S_COLOR;
                    }
                }
            }
            Tool::Crop => {
                self.drag = Some(Drag::Crop { a: p });
                self.crop = None;
            }
            Tool::Marquee => self.drag = Some(Drag::Marquee { a: p, b: p, mode: mode_of(mods) }),
            Tool::Lasso => self.drag = Some(Drag::Lasso { pts: vec![p], mode: mode_of(mods) }),
            Tool::Wand => {
                let m = Mask::flood(self.doc.layers[li].pix.data(), w, h, p.0.floor() as i32, p.1.floor() as i32, self.opts.tol, self.opts.contiguous);
                let n = Mask::combine(self.doc.sel.as_deref(), m, mode_of(mods));
                self.set_sel(n);
                return self.commit(&tr("Sihirli değnek"));
            }
            Tool::Brush | Tool::Eraser | Tool::Draw | Tool::Stamp | Tool::Heal | Tool::Tone | Tool::Focus if self.edit_mask && self.doc.layers[li].mask.is_some() && matches!(self.tool, Tool::Brush | Tool::Eraser) => {
                // maske boyama: ön planın parlaklığı kadar göster, silgi gizler
                let orig = self.doc.layers[li].mask.clone().unwrap_or_else(|| Arc::new(Mask::rect(w, h, IRect::new(0, 0, w as i32, h as i32))));
                let lum = (0.299 * self.fg[0] as f32 + 0.587 * self.fg[1] as f32 + 0.114 * self.fg[2] as f32) as u8;
                let value = if self.tool == Tool::Eraser { 0 } else { lum };
                let mut stroke = Box::new(Stroke::new(w, h, self.brush(false)));
                let r = stroke.stamp_to(p.0, p.1);
                let mut m = (*orig).clone();
                stroke.apply_mask(&orig.data, &mut m.data, r.pad(1), value);
                self.doc.layers[li].mask = Some(Arc::new(m));
                self.dirty_all();
                self.drag = Some(Drag::MaskBrush { stroke, orig, layer: li, value });
            }
            Tool::Brush | Tool::Eraser | Tool::Draw | Tool::Stamp | Tool::Heal | Tool::Tone | Tool::Focus => {
                let fx = match self.tool {
                    Tool::Tone => if self.opts.burn { Fx::Burn } else { Fx::Dodge },
                    Tool::Focus => if self.opts.sharpen { Fx::Sharpen } else { Fx::Blur },
                    Tool::Stamp | Tool::Heal => {
                        if mods & 1 != 0 {
                            // Alt+tık: kaynak noktası
                            self.clone_src = Some(p);
                            self.view_dirty = true;
                            return 0;
                        }
                        let Some(src) = self.clone_src else {
                            return 0;
                        };
                        let (dx, dy) = ((p.0 - src.0).round() as i32, (p.1 - src.1).round() as i32);
                        if self.tool == Tool::Stamp { Fx::Clone { dx, dy } } else { Fx::Heal { dx, dy } }
                    }
                    _ => Fx::Paint,
                };
                self.rasterize(li);
                let orig = self.doc.layers[li].pix.clone();
                let mut stroke = Box::new(Stroke::new(w, h, Brush { fx, ..self.brush(self.tool == Tool::Eraser) }));
                let r = stroke.stamp_to(p.0, p.1);
                let sel = self.sel_arc();
                stroke.apply(&orig, Arc::make_mut(&mut self.doc.layers[li].pix), sel.as_deref(), r.pad(1));
                self.dirty_rect(r);
                self.drag = Some(Drag::Brush { stroke, orig, layer: li });
            }
            Tool::Bucket => {
                self.rasterize(li);
                let sel = self.sel_arc();
                let np = tools::bucket(&self.doc.layers[li].pix, p.0.floor() as i32, p.1.floor() as i32, self.opts.tol, self.opts.contiguous, self.fg, self.opts.opacity, sel.as_deref());
                self.doc.layers[li].pix = Arc::new(np);
                self.dirty_all();
                return self.commit(&tr("Boya kovası"));
            }
            Tool::Gradient => {
                self.rasterize(li);
                self.drag = Some(Drag::Gradient { a: p, b: p, orig: self.doc.layers[li].pix.clone(), layer: li });
            }
            Tool::Shape | Tool::Arrow | Tool::Rect => {
                self.rasterize(li);
                self.drag = Some(Drag::Shape { a: p, b: p, orig: self.doc.layers[li].pix.clone(), layer: li, shift: mods & 2 != 0 });
            }
            Tool::Blur => self.drag = Some(Drag::BlurRect { a: p, b: p }),
            Tool::Move => {
                if self.doc.layers[li].text.is_some() {
                    let t = self.doc.layers[li].text.as_ref().map(|t| (t.x, t.y)).unwrap_or((0.0, 0.0));
                    self.drag = Some(Drag::TextMove { a: p, b: p, orig: t, layer: li });
                } else {
                    self.drag = Some(Drag::Move { a: p, b: p, orig: self.doc.layers[li].pix.clone(), layer: li });
                }
            }
            Tool::Text => return self.text_click(p),
        }
        self.view_dirty = true;
        0
    }

    fn text_click(&mut self, p: (f32, f32)) -> u32 {
        // üstteki yazı katmanına isabet
        let hit = (0..self.doc.layers.len()).rev().find(|&i| {
            let l = &self.doc.layers[i];
            l.visible && l.text.as_ref().map(|t| {
                let r = text::bounds_rect(t);
                p.0 >= r.x0 as f32 && p.0 < r.x1 as f32 && p.1 >= r.y0 as f32 && p.1 < r.y1 as f32
            }).unwrap_or(false)
        });
        if let Some(i) = hit {
            self.doc.active = i;
            let t = self.doc.layers[i].text.as_ref().map(|t| (t.x, t.y)).unwrap_or((0.0, 0.0));
            self.drag = Some(Drag::TextMove { a: p, b: p, orig: t, layer: i });
            self.view_dirty = true;
            return S_LAYERS | S_TEXT;
        }
        let mut td = TextData::new(p.0, p.1, self.fg);
        td.size = (self.doc.w.min(self.doc.h) as f32 / 14.0).clamp(24.0, 200.0);
        self.doc.new_layer(&td.text.clone());
        let li = self.doc.active;
        self.doc.layers[li].pix = Arc::new(text::render(self.doc.w, self.doc.h, &td));
        self.doc.layers[li].text = Some(td);
        self.dirty_all();
        self.commit(&tr("Yazı ekle")) | S_TEXT
    }

    fn moved(&mut self, p: (f32, f32)) -> u32 {
        let (w, h) = (self.doc.w, self.doc.h);
        let sel = self.sel_arc();
        match &mut self.drag {
            None => {
                if matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Draw | Tool::Stamp | Tool::Heal | Tool::Tone | Tool::Focus) {
                    self.view_dirty = true;
                }
            }
            Some(Drag::Brush { stroke, orig, layer }) => {
                let r = stroke.stamp_to(p.0, p.1);
                let li = *layer;
                stroke.apply(orig, Arc::make_mut(&mut self.doc.layers[li].pix), sel.as_deref(), r.pad(1));
                self.dirty_rect(r);
            }
            Some(Drag::MaskBrush { stroke, orig, layer, value }) => {
                let r = stroke.stamp_to(p.0, p.1);
                let li = *layer;
                let mut m = self.doc.layers[li].mask.as_deref().cloned().unwrap_or_else(|| (**orig).clone());
                stroke.apply_mask(&orig.data, &mut m.data, r.pad(1), *value);
                self.doc.layers[li].mask = Some(Arc::new(m));
                self.dirty_rect(r);
            }
            Some(Drag::Marquee { b, .. }) | Some(Drag::Gradient { b, .. }) | Some(Drag::Shape { b, .. }) | Some(Drag::Move { b, .. }) | Some(Drag::TextMove { b, .. }) | Some(Drag::BlurRect { b, .. }) => {
                *b = p;
                self.view_dirty = true;
            }
            Some(Drag::Lasso { pts, .. }) => {
                if pts.last().map(|l| (l.0 - p.0).hypot(l.1 - p.1) > 1.5).unwrap_or(true) {
                    pts.push(p);
                }
                self.view_dirty = true;
            }
            Some(Drag::Crop { a }) => {
                let a = *a;
                self.crop = Some(tools::drag_rect(a, p, self.opts.aspect, w, h));
                self.view_dirty = true;
            }
            Some(Drag::Pan { .. }) => {}
        }
        0
    }

    /// Sürüklemeye bağlı ön izlemeleri (taşı, degrade, şekil) bir kez hesaplar; zamanlayıcı çağırır
    fn tick_drag(&mut self) {
        let (w, h) = (self.doc.w, self.doc.h);
        let sel = self.sel_arc();
        let (fg, bg, o) = (self.fg, self.bg, (self.opts.size, self.opts.shape, self.opts.shape_fill, self.opts.shape_stroke, self.opts.radial, self.opts.fade, self.opts.opacity));
        let tool = self.tool;
        let pro = self.pro;
        let mut changed = false;
        match &self.drag {
            Some(Drag::Move { a, b, orig, layer }) => {
                let np = tools::shift(orig, (b.0 - a.0).round() as i32, (b.1 - a.1).round() as i32);
                self.doc.layers[*layer].pix = Arc::new(np);
                changed = true;
            }
            Some(Drag::TextMove { a, b, orig, layer }) => {
                if let Some(t) = &mut self.doc.layers[*layer].text {
                    t.x = orig.0 + b.0 - a.0;
                    t.y = orig.1 + b.1 - a.1;
                    let np = text::render(w, h, t);
                    self.doc.layers[*layer].pix = Arc::new(np);
                    changed = true;
                }
            }
            Some(Drag::Gradient { a, b, orig, layer }) => {
                let kind = if o.4 { GradKind::Radial } else { GradKind::Linear };
                let np = tools::gradient(orig, *a, *b, kind, fg, bg, o.5, sel.as_deref());
                self.doc.layers[*layer].pix = Arc::new(np);
                changed = true;
            }
            Some(Drag::Shape { a, b, orig, layer, shift }) => {
                let mut b2 = *b;
                let kind = match tool {
                    Tool::Arrow => ShapeKind::Arrow,
                    Tool::Rect => ShapeKind::Rect,
                    _ => o.1,
                };
                if *shift && matches!(kind, ShapeKind::Rect | ShapeKind::Ellipse) {
                    let d = (b.0 - a.0).abs().max((b.1 - a.1).abs());
                    b2 = (a.0 + d * if b.0 < a.0 { -1.0 } else { 1.0 }, a.1 + d * if b.1 < a.1 { -1.0 } else { 1.0 });
                }
                let (fill, stroke) = match kind {
                    ShapeKind::Line | ShapeKind::Arrow => (None, Some((fg, o.0))),
                    _ if !pro => (o.2.then_some(fg), Some((fg, o.0))),
                    _ => {
                        let f = o.2.then_some(fg);
                        let s = o.3.then_some((bg, o.0));
                        if f.is_none() && s.is_none() { (Some(fg), None) } else { (f, s) }
                    }
                };
                let sh = tools::render_shape(w, h, kind, *a, b2, fill, stroke);
                self.doc.layers[*layer].pix = Arc::new(tools::over(orig, &sh, sel.as_deref()));
                changed = true;
            }
            _ => {}
        }
        if changed {
            self.dirty_all();
        }
    }

    fn finish(&mut self, p: (f32, f32)) -> u32 {
        let (w, h) = (self.doc.w, self.doc.h);
        let Some(d) = self.drag.take() else { return 0 };
        self.view_dirty = true;
        match d {
            Drag::Brush { layer, .. } => {
                let _ = layer;
                let label = match self.tool {
                    Tool::Eraser => tr("Silgi"),
                    Tool::Stamp => tr("Klon damgası"),
                    Tool::Heal => tr("İyileştirme"),
                    Tool::Tone => tr("Açıkla / karart"),
                    Tool::Focus => tr("Bulanık / keskin"),
                    _ => tr("Fırça"),
                };
                self.commit(&label)
            }
            Drag::MaskBrush { .. } => self.commit(&tr("Maske boya")),
            Drag::Marquee { a, mode, .. } => {
                let r = tools::drag_rect(a, p, None, w, h);
                if r.w() < 3 && r.h() < 3 {
                    if mode == SelMode::New {
                        self.set_sel(None);
                        return self.commit(&tr("Seçimi kaldır"));
                    }
                    return 0;
                }
                let m = if self.opts.ellipse { Mask::ellipse(w, h, r) } else { Mask::rect(w, h, r) };
                let n = Mask::combine(self.doc.sel.as_deref(), m, mode);
                self.set_sel(n);
                self.commit(&tr("Seçim"))
            }
            Drag::Lasso { pts, mode } => {
                if pts.len() < 3 {
                    return 0;
                }
                let m = Mask::polygon(w, h, &pts);
                let n = Mask::combine(self.doc.sel.as_deref(), m, mode);
                self.set_sel(n);
                self.commit(&tr("Seçim"))
            }
            Drag::Crop { a } => {
                let r = tools::drag_rect(a, p, self.opts.aspect, w, h);
                self.crop = if r.w() >= 4 && r.h() >= 4 { Some(r) } else { None };
                S_SEL
            }
            Drag::Gradient { .. } => self.finish_preview(d, p, &tr("Degrade")),
            Drag::Shape { .. } => self.finish_preview(d, p, &tr("Şekil")),
            Drag::Move { .. } => self.finish_preview(d, p, &tr("Taşı")),
            Drag::TextMove { .. } => self.finish_preview(d, p, &tr("Yazıyı taşı")) | S_TEXT,
            Drag::BlurRect { a, .. } => {
                let r = tools::drag_rect(a, p, None, w, h);
                if r.w() < 4 || r.h() < 4 {
                    return 0;
                }
                let li = self.doc.active;
                self.rasterize(li);
                let region = Mask::rect(w, h, r);
                let mask = Mask::combine(self.doc.sel.as_deref(), region.clone(), SelMode::Intersect).unwrap_or(region);
                let op = &fx::OPS[fx::op_index("blur").unwrap_or(0)];
                let src = self.doc.layers[li].pix.clone();
                let blurred = fx::run(op, &[self.opts.size.max(2.0)], &src);
                self.doc.layers[li].pix = Arc::new(select::through_sel(&src, &blurred, Some(&mask)));
                self.dirty_all();
                self.commit(&tr("Bulanıklaştır"))
            }
            Drag::Pan { .. } => 0,
        }
    }

    /// Taşı / degrade / şekil / yazı taşıma: son konumla ön izlemeyi bir kez hesapla, yer değiştirmediyse geri al
    fn finish_preview(&mut self, mut d: Drag, p: (f32, f32), label: &str) -> u32 {
        let (moved, restore) = match &mut d {
            Drag::Gradient { a, b, orig, layer } | Drag::Shape { a, b, orig, layer, .. } | Drag::Move { a, b, orig, layer } => {
                *b = p;
                ((p.0 - a.0).abs() + (p.1 - a.1).abs() > 0.5, Some((*layer, orig.clone())))
            }
            Drag::TextMove { a, b, .. } => {
                *b = p;
                ((p.0 - a.0).abs() + (p.1 - a.1).abs() > 0.5, None)
            }
            _ => (false, None),
        };
        self.drag = Some(d);
        self.tick_drag();
        self.drag = None;
        if !moved {
            if let Some((l, orig)) = restore {
                self.doc.layers[l].pix = orig;
            }
            self.dirty_all();
            return S_LAYERS | S_TEXT;
        }
        self.commit(label)
    }

    // ───────────── seçim eylemleri ─────────────

    fn sel_action(&mut self, a: &str) -> u32 {
        let (w, h) = (self.doc.w, self.doc.h);
        match a {
            "none" => self.set_sel(None),
            "all" => self.set_sel(Some(Mask::full(w, h))),
            "invert" => {
                let m = self.doc.sel.as_ref().map(|m| m.invert()).unwrap_or_else(|| Mask::full(w, h));
                self.set_sel(Some(m));
            }
            "grow" | "shrink" | "feather" => {
                let Some(m) = self.doc.sel.clone() else { return 0 };
                let n = match a {
                    "grow" => m.grow(8.0),
                    "shrink" => m.grow(-8.0),
                    _ => m.feather(6.0),
                };
                self.set_sel(Some(n));
            }
            _ => return 0,
        }
        let label = match a {
            "none" => tr("Seçimi kaldır"),
            "all" => tr("Tümünü seç"),
            "invert" => tr("Seçimi ters çevir"),
            "grow" => tr("Seçimi genişlet"),
            "shrink" => tr("Seçimi daralt"),
            _ => tr("Seçimi yumuşat"),
        };
        self.commit(&label)
    }

    fn clear_selection_pixels(&mut self) -> u32 {
        let li = self.doc.active;
        let Some(sel) = self.sel_arc() else { return 0 };
        self.rasterize(li);
        let empty = doc::blank(self.doc.w, self.doc.h);
        let src = self.doc.layers[li].pix.clone();
        // seçili alanı sil: orijinal ile boş resmi seçimin tersiyle karıştır
        self.doc.layers[li].pix = Arc::new(select::through_sel(&src, &empty, Some(&sel)));
        self.dirty_all();
        self.commit(&tr("Seçimi sil"))
    }

    fn crop_apply(&mut self) -> u32 {
        let Some(r) = self.crop.take() else { return 0 };
        if !self.doc.crop(r) {
            return 0;
        }
        self.comp = vec![0; (self.doc.w * self.doc.h * 4) as usize];
        self.fit();
        self.dirty_all();
        self.commit(&tr("Kırp"))
    }

    // ───────────── katmanlar ─────────────

    fn layer_action(&mut self, a: &str) -> u32 {
        let (w, h) = (self.doc.w, self.doc.h);
        let li = self.doc.active;
        if a == "mask-edit" {
            if self.doc.layers[li].mask.is_some() {
                self.edit_mask = !self.edit_mask;
            }
            return S_LAYERS;
        }
        let ok = match a {
            "mask-add" if self.doc.layers[li].mask.is_none() => {
                // seçim varsa yalnızca seçilen yer görünür, yoksa her yer görünür
                let m = match &self.doc.sel {
                    Some(s) => (**s).clone(),
                    None => Mask::rect(w, h, IRect::new(0, 0, w as i32, h as i32)),
                };
                self.doc.layers[li].mask = Some(Arc::new(m));
                self.doc.sel = None;
                self.edit_mask = true;
                true
            }
            "mask-del" if self.doc.layers[li].mask.is_some() => {
                self.doc.layers[li].mask = None;
                self.edit_mask = false;
                true
            }
            "mask-apply" if self.doc.layers[li].mask.is_some() => {
                let m = self.doc.layers[li].mask.take().unwrap_or_else(|| Arc::new(Mask::empty(w, h)));
                let mut p = (*self.doc.layers[li].pix).clone();
                for (px, &mv) in p.data_mut().chunks_exact_mut(4).zip(m.data.iter()) {
                    for c in px.iter_mut() {
                        *c = ((*c as u32 * mv as u32 + 127) / 255) as u8;
                    }
                }
                self.doc.layers[li].pix = Arc::new(p);
                self.doc.layers[li].text = None;
                self.edit_mask = false;
                true
            }
            "add" => {
                self.doc.new_layer(&trf("Katman {0}", &[&(self.doc.next_id - 1)]));
                true
            }
            "dup" => {
                self.doc.duplicate_layer();
                true
            }
            "delete" => self.doc.delete_layer(),
            "merge" => self.doc.merge_down(),
            "up" => self.doc.move_layer(1),
            "down" => self.doc.move_layer(-1),
            _ => false,
        };
        if !ok {
            return 0;
        }
        self.dirty_all();
        let label = match a {
            "add" => tr("Yeni katman"),
            "dup" => tr("Katmanı çoğalt"),
            "delete" => tr("Katmanı sil"),
            "merge" => tr("Alttakiyle birleştir"),
            "mask-add" => tr("Maske ekle"),
            "mask-del" => tr("Maskeyi sil"),
            "mask-apply" => tr("Maskeyi uygula"),
            _ => tr("Katmanı taşı"),
        };
        self.commit(&label) | S_TEXT
    }

    fn text_edit(&mut self, f: impl FnOnce(&mut TextData)) -> u32 {
        let li = self.doc.active;
        let (w, h) = (self.doc.w, self.doc.h);
        let Some(t) = &mut self.doc.layers[li].text else { return 0 };
        f(t);
        let first = t.text.lines().next().unwrap_or("").chars().take(24).collect::<String>();
        let np = text::render(w, h, t);
        self.doc.layers[li].pix = Arc::new(np);
        if !first.is_empty() {
            self.doc.layers[li].name = first;
        }
        self.dirty_all();
        self.commit_merged(&tr("Yazıyı düzenle")) | S_TEXT
    }

    fn overlays(&self) -> Vec<Ov> {
        let mut v = Vec::new();
        match (&self.drag, self.crop) {
            (Some(Drag::Marquee { a, b, .. }), _) => {
                let r = tools::drag_rect(*a, *b, None, self.doc.w, self.doc.h);
                v.push(Ov::Poly { pts: if self.opts.ellipse { render::ellipse_poly(r) } else { render::rect_poly(r) }, closed: true });
            }
            (Some(Drag::BlurRect { a, b }), _) => {
                v.push(Ov::Poly { pts: render::rect_poly(tools::drag_rect(*a, *b, None, self.doc.w, self.doc.h)), closed: true });
            }
            (Some(Drag::Lasso { pts, .. }), _) => v.push(Ov::Poly { pts: pts.clone(), closed: true }),
            (_, Some(r)) if self.tool == Tool::Crop => v.push(Ov::Crop(r)),
            _ => {}
        }
        if self.tool == Tool::Text {
            if let Some(t) = &self.doc.active_layer().text {
                v.push(Ov::Poly { pts: render::rect_poly(text::bounds_rect(t)), closed: true });
            }
        }
        if matches!(self.tool, Tool::Stamp | Tool::Heal) {
            // kaynak işareti: sürüklerken hedefle birlikte hareket eder
            let mut at = self.clone_src;
            if let (Some(src), Some(Drag::Brush { stroke, .. })) = (self.clone_src, &self.drag) {
                if let Fx::Clone { dx, dy } | Fx::Heal { dx, dy } = stroke.brush.fx {
                    if let Some((hx, hy)) = self.hover {
                        at = Some((hx - dx as f32, hy - dy as f32));
                    }
                }
                let _ = src;
            }
            if let Some((cx, cy)) = at {
                v.push(Ov::Poly { pts: vec![(cx - 7.0, cy), (cx + 7.0, cy)], closed: false });
                v.push(Ov::Poly { pts: vec![(cx, cy - 7.0), (cx, cy + 7.0)], closed: false });
            }
        }
        if (self.drag.is_none() || matches!(self.drag, Some(Drag::Brush { .. }))) && matches!(self.tool, Tool::Brush | Tool::Eraser | Tool::Draw | Tool::Stamp | Tool::Heal | Tool::Tone | Tool::Focus) {
            if let Some((hx, hy)) = self.hover {
                let r = self.opts.size / 2.0;
                v.push(Ov::Poly { pts: (0..40).map(|i| { let a = i as f32 / 40.0 * std::f32::consts::TAU; (hx + a.cos() * r, hy + a.sin() * r) }).collect(), closed: true });
            }
        }
        v
    }

    /// Kirli bölgeyi birleştirir; görünüm kirliyse yeni görüntüyü üretir
    fn frame(&mut self) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
        if !self.comp_dirty.is_empty() {
            let r = self.comp_dirty;
            let ovr = self.ovr.as_ref().map(|(i, p)| (*i, p));
            doc::composite(&self.doc, &mut self.comp, r, ovr);
            self.comp_dirty = IRect::EMPTY;
            self.view_dirty = true;
        }
        if !self.view_dirty {
            return None;
        }
        self.view_dirty = false;
        let vp = self.vp();
        let ovs = self.overlays();
        let px = render::render_view(&self.comp, self.doc.w, self.doc.h, &vp, self.doc.sel.as_deref(), &ovs);
        Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, vp.w, vp.h))
    }
}

// ───────────── arayüz eşzamanlama ─────────────

fn layer_thumb(l: &doc::Layer, w: u32, h: u32) -> Image {
    let (tw, th) = (36u32, 36u32);
    let sc = (tw as f32 / w as f32).min(th as f32 / h as f32);
    let (ow, oh) = (((w as f32 * sc).round() as u32).max(1), ((h as f32 * sc).round() as u32).max(1));
    let mut px = vec![0u8; (ow * oh * 4) as usize];
    let d = l.pix.data();
    for y in 0..oh {
        for x in 0..ow {
            let (sx, sy) = (((x as f32 + 0.5) / sc) as u32, ((y as f32 + 0.5) / sc) as u32);
            let s = ((sy.min(h - 1) * w + sx.min(w - 1)) * 4) as usize;
            let o = ((y * ow + x) * 4) as usize;
            px[o..o + 4].copy_from_slice(&d[s..s + 4]);
        }
    }
    Image::from_rgba8_premultiplied(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(&px, ow, oh))
}

fn tools_for(pro: bool) -> Vec<PhotoToolRow> {
    let t = |key: &str, icon: &str, label: String, hint: &str| PhotoToolRow { key: key.into(), icon: icon.into(), label: label.into(), hint: hint.into() };
    if pro {
        vec![
            t("move", "move", tr("Taşı"), "V"),
            t("marquee", "square", tr("Seçim çerçevesi"), "M"),
            t("lasso", "lasso", tr("Kement"), "L"),
            t("wand", "wand", tr("Sihirli değnek"), "W"),
            t("crop", "crop", tr("Kırp"), "C"),
            t("picker", "pipette", tr("Damlalık"), "I"),
            t("brush", "brush", tr("Fırça"), "B"),
            t("eraser", "eraser", tr("Silgi"), "E"),
            t("stamp", "copy", tr("Klon damgası"), "S"),
            t("heal", "sparkles", tr("İyileştirme fırçası"), "J"),
            t("tone", "sun", tr("Açıkla / karart"), "O"),
            t("focus", "droplet", tr("Bulanık / keskin"), "R"),
            t("gradient", "palette", tr("Degrade"), "G"),
            t("bucket", "bucket", tr("Boya kovası"), "K"),
            t("text", "type", tr("Yazı"), "T"),
            t("shape", "shapes", tr("Şekil"), "U"),
            t("hand", "hand", tr("El"), "H"),
            t("zoom", "zoom-in", tr("Yakınlaştır"), "Z"),
        ]
    } else {
        vec![
            t("adjust", "sun", tr("Ayarla"), "J"),
            t("crop", "crop", tr("Kırp"), "C"),
            t("draw", "brush", tr("Çiz"), "B"),
            t("text", "type", tr("Yazı"), "T"),
            t("arrow", "arrow-up-right", tr("Ok"), "A"),
            t("rect", "square", tr("Kutu"), "U"),
            t("blur", "droplet", tr("Bulanıklaştır"), "X"),
        ]
    }
}

const SIMPLE_PRESETS: [[f32; 6]; 7] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [0.0, 10.0, 35.0, 0.0, 0.0, 0.0],
    [0.0, 18.0, -15.0, 10.0, 45.0, 0.0],
    [0.0, 12.0, -100.0, 0.0, 0.0, 0.0],
    [0.0, 5.0, 0.0, 0.0, 0.0, 1.0],
    [0.0, 0.0, -5.0, -30.0, 0.0, 0.0],
    [-15.0, 12.0, 0.0, -25.0, 35.0, 0.0],
];

fn preset_label(i: usize) -> String {
    match i {
        0 => tr("Yok"),
        1 => tr("Canlı"),
        2 => tr("Sinematik"),
        3 => tr("Siyah-Beyaz"),
        4 => tr("Sepya"),
        5 => tr("Soğuk"),
        _ => tr("Gece"),
    }
}

fn fmt_val(p: &fx::ParamDef, v: f32) -> String {
    if p.max - p.min >= 20.0 {
        format!("{}", v.round())
    } else {
        format!("{v:.2}")
    }
}

fn sync_adjust(st: &PhotoState, e: &Editor) {
    let ops: Vec<PhotoOpRow> = fx::OPS.iter().filter(|o| o.id != "simple").map(|o| PhotoOpRow { key: o.id.into(), label: tr(o.label).into(), on: false }).collect();
    st.set_ops(ModelRc::new(VecModel::from(ops)));
    match &e.adjust {
        Some(a) => {
            let op = &fx::OPS[a.op];
            st.set_adjusting(true);
            st.set_adjust_title(tr(op.label).into());
            let rows: Vec<PhotoParam> = op.params.iter().take(op.shown).enumerate().map(|(i, p)| {
                let v = a.vals.get(i).copied().unwrap_or(p.def);
                PhotoParam { label: tr(p.label).into(), min: p.min, max: p.max, value: v, text: fmt_val(p, v).into() }
            }).collect();
            st.set_params(ModelRc::new(VecModel::from(rows)));
            let pre: Vec<PhotoOpRow> = if e.pro {
                Vec::new()
            } else {
                SIMPLE_PRESETS.iter().enumerate().map(|(i, v)| PhotoOpRow { key: i.to_string().into(), label: preset_label(i).into(), on: a.vals.len() == 6 && a.vals.iter().zip(v).all(|(x, y)| (x - y).abs() < 0.01) }).collect()
            };
            st.set_presets(ModelRc::new(VecModel::from(pre)));
        }
        None => {
            st.set_adjusting(false);
            st.set_params(ModelRc::new(VecModel::from(Vec::<PhotoParam>::new())));
            st.set_presets(ModelRc::new(VecModel::from(Vec::<PhotoOpRow>::new())));
        }
    }
}

fn sync(app: &App, flags: u32) {
    let st = app.global::<PhotoState>();
    with_ed(|e| {
        if flags & S_TOOLS != 0 {
            st.set_pro(e.pro);
            st.set_tools(ModelRc::new(VecModel::from(tools_for(e.pro))));
        }
        st.set_tool(e.tool.key().into());
        st.set_hint(e.tool.hint().into());
        st.set_can_undo(e.hist.can_undo());
        st.set_can_redo(e.hist.can_redo());
        st.set_dirty(e.dirty);
        st.set_busy(e.busy);
        st.set_has_sel(e.doc.sel.is_some());
        st.set_has_crop(e.crop.is_some());
        st.set_name(e.name.clone().into());
        st.set_info(format!("{}×{}", e.doc.w, e.doc.h).into());
        st.set_zoom_text(e.zoom_text().into());
        if flags & S_COLOR != 0 {
            st.set_fg(col(e.fg));
            st.set_bg(col(e.bg));
            st.set_editing_bg(e.editing_bg);
            let (h, s, v) = e.hsv;
            st.set_hue(h);
            st.set_sat(s);
            st.set_val(v);
            let hc = crate::skinedit::hsv_to_rgb(h, 1.0, 1.0);
            st.set_hue_color(col(hc));
            st.set_hex(hex_of(e.cur_color()).into());
        }
        if flags & S_OPTS != 0 {
            st.set_size(e.opts.size);
            st.set_hardness(e.opts.hardness);
            st.set_opacity(e.opts.opacity);
            st.set_tol(e.opts.tol as f32);
            st.set_contiguous(e.opts.contiguous);
            st.set_sel_shape(if e.opts.ellipse { "ellipse" } else { "rect" }.into());
            st.set_shape_kind(match e.opts.shape {
                ShapeKind::Rect => "rect",
                ShapeKind::Ellipse => "ellipse",
                ShapeKind::Line => "line",
                ShapeKind::Arrow => "arrow",
            }.into());
            st.set_shape_fill(e.opts.shape_fill);
            st.set_shape_stroke(e.opts.shape_stroke);
            st.set_grad_kind(if e.opts.radial { "radial" } else { "linear" }.into());
            st.set_grad_fade(e.opts.fade);
            st.set_fx_mode(match e.tool {
                Tool::Tone => if e.opts.burn { "burn" } else { "dodge" },
                _ => if e.opts.sharpen { "sharpen" } else { "blur" },
            }.into());
        }
        if flags & S_LAYERS != 0 {
            let rows: Vec<PhotoLayerRow> = e.doc.layers.iter().enumerate().map(|(i, l)| PhotoLayerRow {
                name: l.name.clone().into(),
                visible: l.visible,
                active: i == e.doc.active,
                thumb: layer_thumb(l, e.doc.w, e.doc.h),
                text: l.text.is_some(),
                blend: tr(l.blend.label()).into(),
                opacity: l.opacity,
                mask: l.mask.is_some(),
            }).collect();
            st.set_layers(ModelRc::new(VecModel::from(rows)));
            let has_mask = e.doc.active_layer().mask.is_some();
            e.edit_mask &= has_mask;
            st.set_layer_mask(has_mask);
            st.set_mask_edit(e.edit_mask);
            let l = e.doc.active_layer();
            st.set_blend_name(tr(l.blend.label()).into());
            st.set_layer_opacity(l.opacity);
            st.set_fx_shadow(l.fx.shadow.is_some());
            st.set_fx_glow(l.fx.glow.is_some());
            st.set_fx_stroke(l.fx.stroke.is_some());
        }
        if flags & (S_TEXT | S_LAYERS) != 0 {
            let l = e.doc.active_layer();
            st.set_layer_text(l.text.is_some());
            if let Some(t) = &l.text {
                if st.get_text_value().as_str() != t.text {
                    st.set_text_value(t.text.clone().into());
                }
                st.set_text_size(t.size);
                st.set_text_bold(t.bold);
                st.set_text_italic(t.italic);
                st.set_text_font(if t.font == 0 { "jakarta" } else { "bricolage" }.into());
                st.set_text_align(["left", "center", "right"][t.align.min(2) as usize].into());
            }
        }
        if flags & S_HIST != 0 {
            let items: Vec<slint::SharedString> = e.hist.items.iter().map(|i| i.label.clone().into()).collect();
            st.set_history(ModelRc::new(VecModel::from(items)));
            st.set_history_index(e.hist.index as i32);
        }
        if flags & S_ADJ != 0 {
            sync_adjust(&st, e);
        }
    });
}

/// Birleştirme + görünümü çiz (yalnızca kirliyse)
fn update(app: &App) {
    let buf = with_ed(|e| e.frame()).flatten();
    if let Some(b) = buf {
        let st = app.global::<PhotoState>();
        st.set_view(Image::from_rgba8(b));
        if let Some(z) = with_ed(|e| e.zoom_text()) {
            st.set_zoom_text(z.into());
        }
    }
}

fn apply(app: &App, flags: u32) {
    if flags != 0 {
        sync(app, flags);
    }
    update(app);
}

fn tick(app: &App) {
    let had = with_ed(|e| {
        if e.drag.is_some() {
            e.tick_drag();
        }
    });
    if had.is_some() {
        update(app);
    }
}

// ───────────── açma / kapama ─────────────

fn file_name(path: &str) -> String {
    std::path::Path::new(path).file_name().and_then(|n| n.to_str()).unwrap_or(path).to_string()
}

fn start_timer(app: &App) {
    let weak = app.as_weak();
    let t = Timer::default();
    t.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        if let Some(a) = weak.upgrade() {
            tick(&a);
        }
    });
    TIMER.with(|c| *c.borrow_mut() = Some(t));
}

fn open_doc(app: &App, doc: Doc, name: &str, source: &str, pro: bool) {
    let mut ed = Editor::new(doc, name, source, pro);
    ed.fit();
    ED.with(|e| *e.borrow_mut() = Some(ed));
    let st = app.global::<PhotoState>();
    st.set_loading(false);
    st.set_open(true);
    st.set_tab("layers".into());
    st.set_text_value("".into());
    start_timer(app);
    sync(app, S_ALL);
    update(app);
}

/// Dosyayı düzenleyicide aç
pub fn open(app: &App, path: &str) {
    let Some(s) = svc() else {
        crate::ui_util::toast(app, "info", &tr("Bu önizlemede kullanılamaz"));
        return;
    };
    let st = app.global::<PhotoState>();
    ED.with(|e| *e.borrow_mut() = None);
    WANT.with(|w| *w.borrow_mut() = Some(path.to_string()));
    st.set_view(Image::default());
    st.set_name(file_name(path).into());
    st.set_pro(pro_enabled());
    st.set_tools(ModelRc::new(VecModel::from(tools_for(pro_enabled()))));
    st.set_loading(true);
    st.set_open(true);
    s.photo_load(path.to_string(), app.as_weak());
}

pub fn loaded(app: &App, path: &str, res: Result<(u32, u32, Vec<u8>), String>) {
    let st = app.global::<PhotoState>();
    if !st.get_open() || WANT.with(|w| w.borrow().as_deref() != Some(path)) {
        return;
    }
    WANT.with(|w| *w.borrow_mut() = None);
    match res {
        Ok((w, h, rgba)) => {
            let doc = Doc::from_rgba(w, h, &rgba, &tr("Arka plan"));
            open_doc(app, doc, &file_name(path), path, pro_enabled());
            guide_once(app);
        }
        Err(e) => {
            st.set_loading(false);
            st.set_open(false);
            crate::ui_util::toast(app, "error", &e);
        }
    }
}

fn guide_once(app: &App) {
    if crate::prefs::get::<bool>("photo.firstRun").unwrap_or(false) {
        return;
    }
    crate::prefs::set("photo.firstRun", &true);
    crate::ashi::guide(app, vec![
        (tr("WestPhoto"), tr("Sol taraftaki araçlarla düzenle; yaptığın her şey geri alınabilir.")),
        (tr("Kopya olarak kaydet"), tr("Orijinal dosya hiçbir zaman değişmez; düzenlenmiş kopya galeriye eklenir.")),
    ]);
}

fn do_close(app: &App) {
    ED.with(|e| *e.borrow_mut() = None);
    WANT.with(|w| *w.borrow_mut() = None);
    TIMER.with(|c| *c.borrow_mut() = None);
    let st = app.global::<PhotoState>();
    st.set_open(false);
    st.set_loading(false);
    st.set_view(Image::default());
    app.invoke_refocus();
}

fn request_close(app: &App) {
    let dirty = with_ed(|e| e.dirty).unwrap_or(false);
    if !dirty {
        do_close(app);
        return;
    }
    let weak = app.as_weak();
    crate::ui_util::confirm(app, &tr("Kaydedilmemiş değişiklikler var"), &tr("Kapatırsan yaptığın düzenlemeler kaybolur."), &tr("Kapat"), true, move |yes| {
        if yes {
            if let Some(a) = weak.upgrade() {
                do_close(&a);
            }
        }
    });
}

pub fn saved(app: &App, res: Result<String, String>, close: bool) {
    with_ed(|e| e.busy = false);
    match res {
        Ok(file) => {
            with_ed(|e| e.dirty = false);
            crate::ui_util::toast(app, "ok", &trf("Kopya olarak kaydedildi: {0}", &[&file]));
            if close {
                do_close(app);
                return;
            }
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
    sync(app, 0);
}

pub fn exported(app: &App, res: Result<(), String>) {
    match res {
        Ok(()) => crate::ui_util::toast(app, "ok", &tr("Dışa aktarıldı")),
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

pub fn copied(app: &App, res: Result<(), String>) {
    match res {
        Ok(()) => crate::ui_util::toast(app, "ok", &tr("Düzenlenmiş görüntü panoya kopyalandı")),
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

fn save(app: &App) {
    let Some(s) = svc() else {
        crate::ui_util::toast(app, "info", &tr("Bu önizlemede kaydedilemez"));
        return;
    };
    let job = with_ed(|e| {
        if e.busy || e.source.is_empty() {
            return None;
        }
        e.busy = true;
        Some((e.source.clone(), e.doc.clone(), !e.pro))
    })
    .flatten();
    match job {
        Some((src, doc, close)) => {
            sync(app, 0);
            s.photo_save(src, doc, close, app.as_weak());
        }
        None => crate::ui_util::toast(app, "info", &tr("Bu önizlemede kaydedilemez")),
    }
}

fn export(app: &App) {
    let Some(s) = svc() else {
        crate::ui_util::toast(app, "info", &tr("Bu önizlemede kullanılamaz"));
        return;
    };
    let Some(name) = with_ed(|e| e.name.clone()) else { return };
    let base = std::path::Path::new(&name).file_stem().and_then(|n| n.to_str()).unwrap_or("west").to_string();
    let weak = app.as_weak();
    crate::ui_util::save_file(&format!("{base}_westphoto.png"), "PNG / JPG", &["png", "jpg"], move |p| {
        let (Some(path), Some(a)) = (p, weak.upgrade()) else { return };
        if let Some(doc) = with_ed(|e| e.doc.clone()) {
            s.photo_export(path, doc, a.as_weak());
        }
    });
}

fn copy(app: &App) {
    let Some(s) = svc() else {
        crate::ui_util::toast(app, "info", &tr("Bu önizlemede kullanılamaz"));
        return;
    };
    if let Some(doc) = with_ed(|e| e.doc.clone()) {
        s.photo_copy(doc, app.as_weak());
    }
}

fn undo_redo(app: &App, redo: bool) {
    with_ed(|e| {
        let st = if redo { e.hist.redo() } else { e.hist.undo() };
        if let Some(d) = st {
            e.set_doc(d);
            e.dirty = true;
        }
    });
    apply(app, S_ALL);
}

fn history_jump(app: &App, i: usize) {
    with_ed(|e| {
        if let Some(d) = e.hist.jump(i) {
            e.set_doc(d);
            e.dirty = true;
        }
    });
    apply(app, S_ALL);
}

fn toggle_pro(app: &App) {
    adjust_cancel_quiet();
    with_ed(|e| {
        e.pro = !e.pro;
        set_pro_enabled(e.pro);
        e.tool = if e.pro { Tool::Brush } else { Tool::Draw };
        e.opts.size = if e.pro { 24.0 } else { 8.0 };
        e.crop = None;
        e.dirty_all();
    });
    apply(app, S_ALL);
}

fn tool_set(app: &App, key: &str) {
    let Some(t) = Tool::from_key(key) else { return };
    adjust_cancel_quiet_if(|e| e.tool == Tool::Adjust || !e.pro);
    let begin_adjust = with_ed(|e| {
        let valid = tools_for(e.pro).iter().any(|r| r.key.as_str() == key);
        if !valid {
            return false;
        }
        e.tool = t;
        e.drag = None;
        if t != Tool::Crop {
            e.crop = None;
        }
        e.view_dirty = true;
        t == Tool::Adjust
    })
    .unwrap_or(false);
    if begin_adjust {
        adjust_begin(app, "simple");
    }
    apply(app, S_ALL & !S_TOOLS);
}

fn adjust_cancel_quiet() {
    with_ed(|e| {
        if e.adjust.take().is_some() {
            e.ovr = None;
            e.dirty_all();
        }
    });
}

fn adjust_cancel_quiet_if(f: impl FnOnce(&Editor) -> bool) {
    if with_ed(|e| f(e)).unwrap_or(false) {
        adjust_cancel_quiet();
    }
}

// ───────────── ayarlamalar ─────────────

fn adjust_begin(app: &App, op_key: &str) {
    with_ed(|e| {
        let Some(oi) = fx::op_index(op_key) else { return };
        let layer = if e.pro { e.doc.active } else { 0 };
        e.adjust = Some(Adjust { op: oi, vals: fx::defaults(&fx::OPS[oi]), layer, src: e.doc.layers[layer].pix.clone(), gen: 0, running: false, again: false, scaled: false });
        e.ovr = None;
    });
    sync(app, S_ADJ);
    adjust_kick(app);
}

fn adjust_kick(app: &App) {
    type Job = (usize, Vec<f32>, Arc<Pixmap>, Option<Arc<Mask>>, u32);
    let job: Option<Job> = with_ed(|e| {
        let sel = e.doc.sel.clone();
        let a = e.adjust.as_mut()?;
        let op = &fx::OPS[a.op];
        if fx::is_neutral(op, &a.vals) {
            e.ovr = None;
            e.dirty_all();
            return None;
        }
        if a.running {
            a.again = true;
            return None;
        }
        a.running = true;
        a.again = false;
        a.gen += 1;
        Some((a.op, a.vals.clone(), a.src.clone(), sel, a.gen))
    })
    .flatten();
    update(app);
    if let Some((op, vals, src, sel, gen)) = job {
        let weak = app.as_weak();
        std::thread::spawn(move || {
            let out = fx::run_preview(&fx::OPS[op], &vals, &src);
            let out = select::through_sel(&src, &out, sel.as_deref());
            let _ = weak.upgrade_in_event_loop(move |a| adjust_done(&a, gen, out));
        });
    }
}

fn adjust_done(app: &App, _gen: u32, out: Pixmap) {
    let again = with_ed(|e| {
        let a = e.adjust.as_mut()?;
        a.running = false;
        let again = a.again;
        let layer = a.layer;
        a.scaled = fx::preview_factor(out.width(), out.height()) > 1;
        e.ovr = Some((layer, out));
        e.dirty_all();
        Some(again)
    })
    .flatten();
    if again == Some(true) {
        adjust_kick(app);
    }
    update(app);
}

fn adjust_apply(app: &App) {
    let flags = with_ed(|e| {
        let a = e.adjust.take()?;
        let op = &fx::OPS[a.op];
        let result = match e.ovr.take() {
            // küçültülmüş önizleme yerine tam çözünürlükte yeniden hesapla
            Some(_) if a.scaled => select::through_sel(&a.src, &fx::run(op, &a.vals, &a.src), e.doc.sel.as_deref()),
            Some((_, p)) => p,
            None if fx::is_neutral(op, &a.vals) => return Some(0),
            None => select::through_sel(&a.src, &fx::run(op, &a.vals, &a.src), e.doc.sel.as_deref()),
        };
        let layer = a.layer.min(e.doc.layers.len() - 1);
        e.doc.layers[layer].pix = Arc::new(result);
        e.doc.layers[layer].text = None;
        e.dirty_all();
        let label = tr(op.label);
        Some(e.commit(&label) | S_ADJ)
    })
    .flatten()
    .unwrap_or(0);
    let again_simple = with_ed(|e| !e.pro && e.tool == Tool::Adjust).unwrap_or(false);
    if again_simple {
        adjust_begin(app, "simple");
    }
    apply(app, flags | S_ADJ);
}

fn adjust_cancel(app: &App) {
    adjust_cancel_quiet();
    let again_simple = with_ed(|e| !e.pro && e.tool == Tool::Adjust).unwrap_or(false);
    if again_simple {
        adjust_begin(app, "simple");
    }
    apply(app, S_ADJ);
}

fn adjust_param(app: &App, i: usize, v: f32) {
    with_ed(|e| {
        if let Some(a) = &mut e.adjust {
            let p = &fx::OPS[a.op].params[i];
            let v = if p.max - p.min >= 20.0 { v.round() } else { (v * 100.0).round() / 100.0 };
            if a.vals.len() <= i {
                a.vals.resize(i + 1, 0.0);
            }
            a.vals[i] = v;
        }
    });
    sync(app, S_ADJ);
    adjust_kick(app);
}

fn adjust_reset(app: &App) {
    with_ed(|e| {
        if let Some(a) = &mut e.adjust {
            a.vals = fx::defaults(&fx::OPS[a.op]);
        }
    });
    sync(app, S_ADJ);
    adjust_kick(app);
}

fn adjust_preset(app: &App, key: &str) {
    let Ok(i) = key.parse::<usize>() else { return };
    with_ed(|e| {
        if let (Some(a), Some(p)) = (&mut e.adjust, SIMPLE_PRESETS.get(i)) {
            a.vals = p.to_vec();
        }
    });
    sync(app, S_ADJ);
    adjust_kick(app);
}

// ───────────── tuş ─────────────

/// WestPhoto açıkken tuş; true = tüketildi
/// Tuş bırakıldı: Boşluk ile kaydırma biter
pub fn key_up(_app: &App, text: &str) {
    if text == " " {
        with_ed(|e| e.space = false);
    }
}

pub fn key(app: &App, text: &str, ctrl: bool, shift: bool) -> bool {
    if text == " " && !ctrl {
        // Boşluk basılıyken sürükleme görünümü kaydırır (Space-to-pan)
        return with_ed(|e| {
            e.space = true;
            true
        })
        .unwrap_or(false);
    }
    if text == "\u{1b}" {
        let (adj, crop, sel) = with_ed(|e| (e.adjust.is_some() && e.pro, e.crop.is_some(), e.doc.sel.is_some())).unwrap_or((false, false, false));
        if adj {
            adjust_cancel(app);
        } else if crop {
            with_ed(|e| e.crop = None);
            apply(app, S_SEL);
        } else if sel {
            let f = with_ed(|e| e.sel_action("none")).unwrap_or(0);
            apply(app, f);
        } else {
            request_close(app);
        }
        return true;
    }
    let mut t = text.to_lowercase();
    if ctrl {
        if let Some(c) = text.chars().next().filter(|c| (*c as u32) >= 1 && (*c as u32) <= 26) {
            t = ((c as u8 + 0x60) as char).to_string();
        }
        match t.as_str() {
            "z" if !shift => undo_redo(app, false),
            "z" | "y" => undo_redo(app, true),
            "s" => save(app),
            "a" => {
                let f = with_ed(|e| e.sel_action("all")).unwrap_or(0);
                apply(app, f);
            }
            "d" => {
                let f = with_ed(|e| e.sel_action("none")).unwrap_or(0);
                apply(app, f);
            }
            "i" => {
                let f = with_ed(|e| e.sel_action("invert")).unwrap_or(0);
                apply(app, f);
            }
            "j" => layer_action(app, "dup"),
            "e" => layer_action(app, "merge"),
            "0" => {
                with_ed(|e| e.fit());
                apply(app, 0);
            }
            "1" => zoom_100(app),
            "+" | "=" => zoom_step(app, 1.0),
            "-" => zoom_step(app, -1.0),
            _ => return false,
        }
        return true;
    }
    if text == "\n" || text == "\r" {
        let (adj, crop) = with_ed(|e| (e.adjust.is_some(), e.crop.is_some())).unwrap_or((false, false));
        if adj {
            adjust_apply(app);
        } else if crop {
            crop_apply(app);
        }
        return adj || crop;
    }
    if text == "\u{7f}" || text == "\u{8}" {
        let f = with_ed(|e| e.clear_selection_pixels()).unwrap_or(0);
        apply(app, f);
        return true;
    }
    // ok tuşları: taşı aracı
    let arrow = match text {
        "\u{f700}" => Some((0, -1)),
        "\u{f701}" => Some((0, 1)),
        "\u{f702}" => Some((-1, 0)),
        "\u{f703}" => Some((1, 0)),
        _ => None,
    };
    if let Some((dx, dy)) = arrow {
        let step = if shift { 10 } else { 1 };
        let f = with_ed(|e| {
            if e.tool != Tool::Move {
                return 0;
            }
            let li = e.doc.active;
            if let Some(t) = &mut e.doc.layers[li].text {
                t.x += (dx * step) as f32;
                t.y += (dy * step) as f32;
                let np = text::render(e.doc.w, e.doc.h, t);
                e.doc.layers[li].pix = Arc::new(np);
            } else {
                let np = tools::shift(&e.doc.layers[li].pix, dx * step, dy * step);
                e.doc.layers[li].pix = Arc::new(np);
            }
            e.dirty_all();
            e.commit_merged(&tr("Taşı"))
        })
        .unwrap_or(0);
        apply(app, f);
        return true;
    }
    let pro = with_ed(|e| e.pro).unwrap_or(true);
    let tool_key = match (pro, t.as_str()) {
        (true, "v") => Some("move"),
        (true, "m") => Some("marquee"),
        (true, "l") => Some("lasso"),
        (true, "w") => Some("wand"),
        (_, "c") => Some("crop"),
        (true, "i") => Some("picker"),
        (true, "b") => Some("brush"),
        (false, "b") => Some("draw"),
        (true, "e") => Some("eraser"),
        (true, "s") => Some("stamp"),
        (true, "j") => Some("heal"),
        (true, "o") => Some("tone"),
        (true, "r") => Some("focus"),
        (true, "g") => Some("gradient"),
        (true, "k") => Some("bucket"),
        (_, "t") => Some("text"),
        (true, "u") => Some("shape"),
        (false, "u") => Some("rect"),
        (true, "h") => Some("hand"),
        (true, "z") => Some("zoom"),
        (false, "a") => Some("arrow"),
        (false, "x") => Some("blur"),
        (false, "j") => Some("adjust"),
        _ => None,
    };
    if let Some(k) = tool_key {
        tool_set(app, k);
        return true;
    }
    match t.as_str() {
        "x" if pro => {
            with_ed(|e| std::mem::swap(&mut e.fg, &mut e.bg));
            sync_colors(app);
        }
        "[" | "]" => {
            with_ed(|e| {
                let f = if t == "]" { 1.2 } else { 1.0 / 1.2 };
                e.opts.size = (e.opts.size * f).round().clamp(1.0, 200.0);
                e.view_dirty = true;
            });
            sync(app, S_OPTS);
            update(app);
        }
        "+" | "=" => zoom_step(app, 1.0),
        "-" => zoom_step(app, -1.0),
        "0" => {
            with_ed(|e| e.fit());
            apply(app, 0);
        }
        _ => return false,
    }
    true
}

fn sync_colors(app: &App) {
    sync(app, S_COLOR);
}

fn zoom_step(app: &App, dir: f32) {
    with_ed(|e| {
        let f = if dir > 0.0 { 1.25 } else { 0.8 };
        let (cx, cy) = (e.view.0 / 2.0, e.view.1 / 2.0);
        e.zoom_at(f, cx, cy);
    });
    apply(app, 0);
}

fn zoom_100(app: &App) {
    with_ed(|e| {
        let (cx, cy) = (e.view.0 / 2.0, e.view.1 / 2.0);
        let f = 1.0 / e.scale;
        e.zoom_at(f, cx, cy);
    });
    apply(app, 0);
}

fn crop_apply(app: &App) {
    let f = with_ed(|e| e.crop_apply()).unwrap_or(0);
    apply(app, f | S_ALL & !S_TOOLS);
}

fn layer_action(app: &App, a: &str) {
    let f = with_ed(|e| e.layer_action(a)).unwrap_or(0);
    apply(app, f);
}

// ───────────── bağlama ─────────────

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc);
    let st = app.global::<PhotoState>();
    macro_rules! on {
        ($m:ident, |$a:ident $(, $p:ident)*| $body:block) => {{
            let weak = app.as_weak();
            st.$m(move |$($p),*| {
                if let Some($a) = weak.upgrade() $body
            });
        }};
    }
    on!(on_close, |a| { request_close(&a); });
    on!(on_save, |a| { save(&a); });
    on!(on_copy, |a| { copy(&a); });
    on!(on_export_image, |a| { export(&a); });
    on!(on_undo, |a| { undo_redo(&a, false); });
    on!(on_redo, |a| { undo_redo(&a, true); });
    on!(on_toggle_pro, |a| { toggle_pro(&a); });
    on!(on_tool_set, |a, k| { tool_set(&a, k.as_str()); });
    on!(on_refocus, |a| { a.invoke_refocus(); });
    on!(on_pointer, |a, x, y, kind, button, mods| {
        let f = with_ed(|e| e.pointer(x, y, kind, button, mods)).unwrap_or(0);
        if f != 0 {
            sync(&a, f);
        }
        if kind == 2 {
            // bırakıldı: son durumu hemen çiz (zamanlayıcıyı bekleme)
            with_ed(|e| { if e.drag.is_some() { e.tick_drag(); } });
            update(&a);
        }
    });
    on!(on_wheel, |a, d, x, y| {
        with_ed(|e| e.zoom_at(if d > 0.0 { 1.12 } else { 1.0 / 1.12 }, x, y));
        apply(&a, 0);
    });
    on!(on_resized, |a, w, h| {
        let sf = a.window().scale_factor();
        with_ed(|e| {
            e.view = (w.max(1.0), h.max(1.0));
            e.sf = sf.max(1.0);
            if e.fitted {
                e.fit();
            }
            e.view_dirty = true;
        });
        update(&a);
    });
    on!(on_zoom_fit, |a| { with_ed(|e| e.fit()); apply(&a, 0); });
    on!(on_zoom_100, |a| { zoom_100(&a); });
    on!(on_zoom_step, |a, d| { zoom_step(&a, d); });
    on!(on_hsv_set, |a, h, s, v| {
        with_ed(|e| {
            let c = crate::skinedit::hsv_to_rgb(h, s, v);
            e.set_color(c);
            e.hsv = (h, s, v);
        });
        sync(&a, S_COLOR);
    });
    on!(on_hex_edited, |a, hex| {
        if let Some(c) = parse_hex(hex.as_str()) {
            with_ed(|e| e.set_color(c));
            sync(&a, S_COLOR);
        }
    });
    on!(on_color_picked, |a, c| {
        with_ed(|e| e.set_color([c.red(), c.green(), c.blue()]));
        sync(&a, S_COLOR);
    });
    on!(on_swap_colors, |a| {
        with_ed(|e| std::mem::swap(&mut e.fg, &mut e.bg));
        sync(&a, S_COLOR);
    });
    on!(on_pick_target, |a, bg| {
        with_ed(|e| e.editing_bg = bg);
        with_ed(|e| { e.hsv = crate::skinedit::rgb_to_hsv(e.cur_color()[0], e.cur_color()[1], e.cur_color()[2]); });
        sync(&a, S_COLOR);
    });
    on!(on_opts_changed, |a| {
        let s = a.global::<PhotoState>();
        with_ed(|e| {
            e.opts.size = s.get_size();
            e.opts.hardness = s.get_hardness();
            e.opts.opacity = s.get_opacity();
            e.opts.tol = s.get_tol().round().max(0.0) as u32;
            e.opts.contiguous = s.get_contiguous();
            e.opts.ellipse = s.get_sel_shape().as_str() == "ellipse";
            e.opts.shape = match s.get_shape_kind().as_str() {
                "ellipse" => ShapeKind::Ellipse,
                "line" => ShapeKind::Line,
                "arrow" => ShapeKind::Arrow,
                _ => ShapeKind::Rect,
            };
            e.opts.shape_fill = s.get_shape_fill();
            e.opts.shape_stroke = s.get_shape_stroke();
            e.opts.radial = s.get_grad_kind().as_str() == "radial";
            e.opts.fade = s.get_grad_fade();
            e.opts.aspect = Editor::aspect_of(s.get_aspect().as_str());
            match (e.tool, s.get_fx_mode().as_str()) {
                (Tool::Tone, m) => e.opts.burn = m == "burn",
                (Tool::Focus, m) => e.opts.sharpen = m == "sharpen",
                _ => {}
            }
            e.view_dirty = true;
        });
        update(&a);
    });
    on!(on_sel_action, |a, k| {
        let f = with_ed(|e| e.sel_action(k.as_str())).unwrap_or(0);
        apply(&a, f);
    });
    on!(on_crop_apply, |a| { crop_apply(&a); });
    on!(on_crop_cancel, |a| { with_ed(|e| { e.crop = None; e.view_dirty = true; }); apply(&a, S_SEL); });
    on!(on_layer_select, |a, i| {
        with_ed(|e| e.doc.active = (i.max(0) as usize).min(e.doc.layers.len() - 1));
        apply(&a, S_LAYERS | S_TEXT);
    });
    on!(on_layer_toggle, |a, i| {
        let f = with_ed(|e| {
            let i = (i.max(0) as usize).min(e.doc.layers.len() - 1);
            e.doc.layers[i].visible = !e.doc.layers[i].visible;
            e.dirty_all();
            e.commit(&tr("Görünürlük"))
        }).unwrap_or(0);
        apply(&a, f);
    });
    on!(on_layer_action, |a, k| { layer_action(&a, k.as_str()); });
    on!(on_blend_step, |a, d| {
        let f = with_ed(|e| {
            let li = e.doc.active;
            e.doc.layers[li].blend = e.doc.layers[li].blend.step(d);
            e.dirty_all();
            e.commit_merged(&tr("Karışım kipi"))
        }).unwrap_or(0);
        apply(&a, f | S_LAYERS);
    });
    on!(on_layer_opacity_set, |a, v| {
        let f = with_ed(|e| {
            let li = e.doc.active;
            e.doc.layers[li].opacity = v.clamp(0.0, 1.0);
            e.dirty_all();
            e.commit_merged(&tr("Katman opaklığı"))
        }).unwrap_or(0);
        apply(&a, f | S_LAYERS);
    });
    on!(on_fx_toggle, |a, k| {
        let f = with_ed(|e| {
            let (fg, bg) = (e.fg, e.bg);
            let li = e.doc.active;
            let fx = &mut e.doc.layers[li].fx;
            match k.as_str() {
                "shadow" => fx.shadow = if fx.shadow.is_some() { None } else { Some(Shadow { dx: 8.0, dy: 8.0, blur: 12.0, color: [0, 0, 0], opacity: 0.6 }) },
                "glow" => fx.glow = if fx.glow.is_some() { None } else { Some(Glow { blur: 24.0, color: fg, opacity: 0.8 }) },
                _ => fx.stroke = if fx.stroke.is_some() { None } else { Some(Outline { width: 4.0, color: bg }) },
            }
            e.dirty_all();
            e.commit(&tr("Katman efekti"))
        }).unwrap_or(0);
        apply(&a, f | S_LAYERS);
    });
    on!(on_text_edited, |a| {
        let v = a.global::<PhotoState>().get_text_value().to_string();
        let f = with_ed(|e| e.text_edit(|t| t.text = v.clone())).unwrap_or(0);
        apply(&a, f & !S_TEXT);
    });
    on!(on_text_opts, |a, k| {
        let size = a.global::<PhotoState>().get_text_size();
        let k = k.to_string();
        let f = with_ed(|e| e.text_edit(|t| match k.as_str() {
            "size" => t.size = size.clamp(8.0, 400.0),
            "bold" => t.bold = !t.bold,
            "italic" => t.italic = !t.italic,
            s if s.starts_with("font:") => t.font = if &s[5..] == "bricolage" { 1 } else { 0 },
            s if s.starts_with("align:") => t.align = match &s[6..] { "center" => 1, "right" => 2, _ => 0 },
            _ => {}
        })).unwrap_or(0);
        apply(&a, f | S_TEXT);
    });
    on!(on_history_jump, |a, i| { history_jump(&a, i.max(0) as usize); });
    on!(on_adjust_op, |a, k| { adjust_begin(&a, k.as_str()); });
    on!(on_adjust_param, |a, i, v| { adjust_param(&a, i.max(0) as usize, v); });
    on!(on_adjust_apply, |a| { adjust_apply(&a); });
    on!(on_adjust_cancel, |a| { adjust_cancel(&a); });
    on!(on_adjust_reset, |a| { adjust_reset(&a); });
    on!(on_preset, |a, k| { adjust_preset(&a, k.as_str()); });
}

pub fn demo(_app: &App) {}

// ───────────── önizleme (WEST_OVERLAY=photo) ─────────────

fn demo_doc() -> Doc {
    let (w, h) = (1280u32, 720u32);
    let mut bg = doc::blank(w, h);
    // gökyüzü: dikey degrade (indigodan şafağa)
    let stops: [(f32, [f32; 3]); 4] = [(0.0, [20.0, 18.0, 58.0]), (0.34, [42.0, 36.0, 104.0]), (0.66, [138.0, 74.0, 114.0]), (1.0, [240.0, 160.0, 112.0])];
    for y in 0..h {
        let t = y as f32 / (h - 1) as f32;
        let i = (0..3).find(|i| t <= stops[i + 1].0).unwrap_or(2);
        let k = ((t - stops[i].0) / (stops[i + 1].0 - stops[i].0)).clamp(0.0, 1.0);
        let c: Vec<u8> = (0..3).map(|j| (stops[i].1[j] + (stops[i + 1].1[j] - stops[i].1[j]) * k) as u8).collect();
        for x in 0..w {
            let o = ((y * w + x) * 4) as usize;
            bg.data_mut()[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    }
    let mut d = Doc::from_pixmap(bg, &tr("Arka plan"));
    // batan güneş ve tepeler
    d.new_layer(&tr("Güneş"));
    let sun = tools::render_shape(w, h, ShapeKind::Ellipse, (760.0, 330.0), (1000.0, 570.0), Some([255, 138, 76]), None);
    d.layers[1].pix = Arc::new(sun);
    d.new_layer(&tr("Tepeler"));
    let mut hills = tools::render_shape(w, h, ShapeKind::Rect, (0.0, 560.0), (1280.0, 720.0), Some([18, 14, 46]), None);
    for (x0, x1, y0) in [(80.0, 420.0, 500.0), (360.0, 760.0, 530.0), (900.0, 1280.0, 510.0)] {
        let s = tools::render_shape(w, h, ShapeKind::Ellipse, (x0, y0), (x1, y0 + 220.0), Some([18, 14, 46]), None);
        hills = tools::over(&hills, &s, None);
    }
    d.layers[2].pix = Arc::new(hills);
    // parıltı: ekran kipinde radyal degrade
    d.new_layer(&tr("Işık"));
    let glow = tools::gradient(&doc::blank(w, h), (880.0, 450.0), (1180.0, 450.0), GradKind::Radial, [255, 214, 160], [0, 0, 0], true, None);
    d.layers[3].pix = Arc::new(glow);
    d.layers[3].blend = Blend::Screen;
    d.layers[3].opacity = 0.75;
    // yazı
    let mut td = TextData::new(70.0, 70.0, [247, 243, 253]);
    td.text = "West Client".into();
    td.font = 1;
    td.size = 120.0;
    d.new_layer("West Client");
    d.layers[4].pix = Arc::new(text::render(w, h, &td));
    d.layers[4].text = Some(td);
    d.layers[4].fx = Effects { shadow: Some(Shadow { dx: 6.0, dy: 8.0, blur: 14.0, color: [0, 0, 0], opacity: 0.55 }), glow: None, stroke: None };
    d
}

/// `WEST_OVERLAY=photo`: örnek görüntüyle düzenleyiciyi açar. `WEST_PHOTO=simple` basit mod; `WEST_PHOTO_TAB`, `WEST_PHOTO_TOOL` isteğe bağlı.
pub fn shot(app: &App, _overlay: &str) {
    let simple = std::env::var("WEST_PHOTO").map(|v| v == "simple").unwrap_or(false);
    let mut d = demo_doc();
    if simple {
        d.layers.truncate(3);
        d.layers[0].pix = Arc::new(doc::flatten_pix(&d));
        d.layers.truncate(1);
        d.active = 0;
    }
    open_doc(app, d, "2026-03-14_21.04.52.png", "", !simple);
    with_ed(|e| {
        e.hist.push(&tr("Yeni katman"), e.doc.clone());
        e.hist.push(&tr("Yazı ekle"), e.doc.clone());
        if e.pro {
            e.doc.active = 4;
            e.set_sel(Some(Mask::ellipse(1280, 720, IRect::new(420, 140, 900, 420))));
            e.hist.push(&tr("Seçim"), e.doc.clone());
            e.tool = Tool::Marquee;
            e.dirty = true;
        } else {
            e.tool = Tool::Adjust;
        }
    });
    if let Ok(t) = std::env::var("WEST_PHOTO_TOOL") {
        if let Some(t) = Tool::from_key(&t) {
            with_ed(|e| e.tool = t);
        }
    }
    sync(app, S_ALL);
    if simple {
        adjust_begin_sync(app);
    }
    if let Ok(tab) = std::env::var("WEST_PHOTO_TAB") {
        app.global::<PhotoState>().set_tab(tab.clone().into());
        if tab == "adjust" && !simple {
            with_ed(|e| {
                e.adjust = Some(Adjust { op: fx::op_index("vignette").unwrap_or(0), vals: vec![60.0, 40.0, 50.0], layer: e.doc.active, src: e.doc.layers[e.doc.active].pix.clone(), gen: 0, running: false, again: false, scaled: false });
            });
            adjust_compute_now();
            sync(app, S_ADJ);
        }
    }
    update(app);
}

/// Başsız önizleme için eşzamanlı ayarlama ön izlemesi
fn adjust_compute_now() {
    with_ed(|e| {
        if let Some(a) = &e.adjust {
            let out = fx::run(&fx::OPS[a.op], &a.vals, &a.src);
            let out = select::through_sel(&a.src, &out, e.doc.sel.as_deref());
            e.ovr = Some((a.layer, out));
            e.dirty_all();
        }
    });
}

fn adjust_begin_sync(app: &App) {
    with_ed(|e| {
        let oi = fx::op_index("simple").unwrap_or(0);
        e.adjust = Some(Adjust { op: oi, vals: SIMPLE_PRESETS[2].to_vec(), layer: 0, src: e.doc.layers[0].pix.clone(), gen: 0, running: false, again: false, scaled: false });
    });
    adjust_compute_now();
    sync(app, S_ADJ);
}


#[cfg(test)]
mod editor_tests {
    use super::*;

    fn ed() -> Editor {
        let mut p = doc::blank(100, 80);
        for px in p.data_mut().chunks_exact_mut(4) {
            px.copy_from_slice(&[255, 255, 255, 255]);
        }
        let mut e = Editor::new(Doc::from_pixmap(p, "bg"), "t.png", "", true);
        e.view = (100.0, 80.0);
        e.scale = 1.0;
        e.off = (0.0, 0.0);
        e
    }

    #[test]
    fn brush_stroke_then_undo_restores_pixels() {
        let mut e = ed();
        e.tool = Tool::Brush;
        e.fg = [255, 0, 0];
        e.opts.size = 10.0;
        e.pointer(10.0, 10.0, 0, 0, 0);
        e.pointer(60.0, 10.0, 1, 0, 0);
        e.pointer(60.0, 10.0, 2, 0, 0);
        let painted = e.doc.layers[0].pix.data()[(10 * 100 + 30) * 4 + 1];
        assert_eq!(painted, 0, "kırmızı çizgi");
        assert_eq!(e.hist.items.len(), 2);
        let back = e.hist.undo().unwrap();
        e.set_doc(back);
        assert_eq!(e.doc.layers[0].pix.data()[(10 * 100 + 30) * 4 + 1], 255);
    }

    #[test]
    fn wand_selects_and_crop_applies() {
        let mut e = ed();
        e.tool = Tool::Wand;
        e.pointer(5.0, 5.0, 0, 0, 0);
        e.pointer(5.0, 5.0, 2, 0, 0);
        assert!(e.doc.sel.is_some());
        e.tool = Tool::Crop;
        e.pointer(10.0, 10.0, 0, 0, 0);
        e.pointer(50.0, 40.0, 1, 0, 0);
        e.pointer(50.0, 40.0, 2, 0, 0);
        assert_eq!(e.crop, Some(IRect::new(10, 10, 50, 40)));
        e.crop_apply();
        assert_eq!((e.doc.w, e.doc.h), (40, 30));
        assert_eq!(e.comp.len(), 40 * 30 * 4);
    }

    #[test]
    fn marquee_selection_limits_bucket_fill() {
        let mut e = ed();
        e.tool = Tool::Marquee;
        e.pointer(0.0, 0.0, 0, 0, 0);
        e.pointer(50.0, 80.0, 1, 0, 0);
        e.pointer(50.0, 80.0, 2, 0, 0);
        e.tool = Tool::Bucket;
        e.fg = [0, 0, 255];
        e.pointer(10.0, 10.0, 0, 0, 0);
        let d = e.doc.layers[0].pix.data();
        assert_eq!(d[(10 * 100 + 10) * 4], 0);
        assert_eq!(d[(10 * 100 + 80) * 4], 255, "seçim dışı boyanmamalı");
    }

    #[test]
    fn shape_drag_commits_one_history_step() {
        let mut e = ed();
        e.tool = Tool::Shape;
        e.fg = [0, 128, 0];
        e.pointer(10.0, 10.0, 0, 0, 0);
        e.pointer(40.0, 40.0, 1, 0, 0);
        e.pointer(40.0, 40.0, 2, 0, 0);
        assert_eq!(e.hist.items.len(), 2);
        assert_eq!(e.doc.layers[0].pix.data()[(25 * 100 + 25) * 4 + 1], 128);
    }
}

#[cfg(test)]
mod perf {
    use super::doc::*;
    use std::sync::Arc;

    /// `cargo test --release -p west-app photo::perf -- --ignored`
    #[test]
    #[ignore]
    fn composite_4k_under_300ms() {
        let (w, h) = (4000u32, 2250u32);
        let mut d = Doc::from_pixmap(blank(w, h), "bg");
        for i in 0..3 {
            d.new_layer("k");
            let l = d.layers.last_mut().unwrap();
            for (j, px) in Arc::make_mut(&mut l.pix).data_mut().chunks_exact_mut(4).enumerate() {
                px.copy_from_slice(&[(j % 251) as u8 / 2, 40, 90, 128]);
            }
            l.opacity = 0.8;
            l.blend = if i == 1 { Blend::Multiply } else { Blend::Normal };
        }
        let t = std::time::Instant::now();
        let p = d.flatten();
        let ms = t.elapsed().as_millis();
        eprintln!("4000x2250, 4 katman: {ms} ms");
        assert!(p.data()[3] > 0);
        assert!(ms < 300, "{ms} ms");
    }
}
