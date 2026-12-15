//! Ayarlar sayfası: sekmeler, gruplar, satırlar; değişiklik anında diske yazılır.
//! Satır yükseklikleri burada hesaplanır (`layout_row`): açıklama metni sarılınca kesilmesin diye genişliğe göre satır sayısı kestirilir.

use crate::i18n::{tr, trf};
use crate::{App, ListRow, SegItem, Services, SetGroup, SetRow, SettingsState, Ufuk};
use slint::{ComponentHandle as _, Model as _, ModelRc, VecModel};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use west_core::settings::Settings;

// ---------------------------------------------------------------- yükseklik hesabı

/// Bir karakterin 12 px'teki yaklaşık genişliği (Plus Jakarta Sans); küçük karakterler dar, büyükler geniş
fn glyph(c: char) -> f32 {
    match c {
        ' ' => 3.2,
        'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '!' | '\'' | '|' | '’' => 3.4,
        'f' | 't' | 'r' | 'I' | '(' | ')' | '-' | '/' => 4.6,
        'm' | 'w' | 'M' | 'W' | '@' | '%' => 10.0,
        '0'..='9' => 6.8,
        c if c.is_uppercase() => 7.8,
        _ => 6.4,
    }
}

/// Metnin `size` px yazı boyundaki yaklaşık genişliği
pub fn text_width(s: &str, size: f32) -> f32 {
    s.chars().map(glyph).sum::<f32>() * size / 12.0
}

/// Kelime sarmayı taklit ederek `width` px'e sığması için gereken satır sayısı. Boş metin 0 satır.
/// Kestirim payı %6: gerçek yazı tipi biraz geniş çıkabilir; fazla yer bırakmak kesilmekten iyidir.
pub fn wrap_lines(text: &str, size: f32, width: f32) -> usize {
    if text.is_empty() {
        return 0;
    }
    let width = width.max(80.0);
    let space = glyph(' ') * size / 12.0 * 1.06;
    let mut lines = 0;
    for para in text.split('\n') {
        let mut line = 0.0f32;
        let mut n = 1;
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let w = text_width(word, size) * 1.06;
            if line > 0.0 && line + space + w > width {
                n += 1;
                line = 0.0;
            }
            if w > width {
                // tek kelime sığmıyorsa Slint onu harf arasından böler
                let extra = (w / width).ceil() as usize - 1;
                n += extra;
                line = w - extra as f32 * width;
            } else {
                line += if line > 0.0 { space + w } else { w };
            }
        }
        lines += n;
    }
    lines
}

/// Satırın hesaplanan ölçüleri
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geo {
    /// başlık + açıklama bölümü yüksekliği
    pub hd: f32,
    /// açıklama metninin yüksekliği
    pub dh: f32,
    /// denetim açıklamanın altına yığıldı mı
    pub st: bool,
    /// satırın toplam yüksekliği
    pub h: f32,
}

pub const LIST_ROW_H: f32 = 26.0;
pub const ACTION_ROW_H: f32 = 46.0;
const MIN_DESC_W: f32 = 240.0;

/// `kind`: satır türü, `cw`: sağdaki denetimin genişliği, `list_n`: liste satırı sayısı, `width`: satırın genişliği
pub fn layout_row(kind: i32, desc: &str, cw: f32, list_n: usize, width: f32) -> Geo {
    let side = if cw > 0.0 { width - 40.0 - cw - 24.0 } else { width - 40.0 };
    let st = cw > 0.0 && side < MIN_DESC_W;
    let descw = if st || cw == 0.0 { width - 40.0 } else { side };
    let lines = wrap_lines(desc, 12.0, descw);
    let dh = 16.0 * lines as f32;
    let hd = if st { 44.0 + dh } else { (44.0 + dh).max(56.0) };
    let list = match kind {
        9 => list_n as f32 * LIST_ROW_H + 10.0,
        10 => list_n as f32 * ACTION_ROW_H + 10.0,
        _ => 0.0,
    };
    let h = if st { hd + 2.0 + 36.0 + 12.0 } else { hd } + list;
    Geo { hd, dh, st, h }
}

// ---------------------------------------------------------------- satır oluşturucular

#[derive(Clone, Default)]
pub struct R {
    key: String,
    title: String,
    desc: String,
    kind: i32,
    on: bool,
    value: String,
    opts: Vec<SegItem>,
    list: Vec<ListRow>,
    extra: String,
    hint: String,
    cw: f32,
}

fn seg(k: &str, l: &str) -> SegItem {
    SegItem { key: k.into(), label: l.into(), count: -1 }
}

fn toggle(key: &str, title: &str, desc: &str, on: bool) -> R {
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 0, on, cw: 50.0, ..Default::default() }
}

fn seg_width(opts: &[SegItem]) -> f32 {
    opts.iter().map(|o| text_width(&o.label, 12.5) * 1.1 + 22.0).sum::<f32>() + 2.0 * opts.len().saturating_sub(1) as f32 + 12.0
}

fn choice(key: &str, title: &str, desc: &str, value: &str, opts: &[(&str, String)]) -> R {
    let o: Vec<SegItem> = opts.iter().map(|(k, l)| seg(k, l)).collect();
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 1, value: value.into(), cw: seg_width(&o), opts: o, ..Default::default() }
}

/// Birden çok seçenek aynı anda açık olabilir
fn multi(key: &str, title: &str, desc: &str, opts: &[(&str, String, bool)]) -> R {
    let o: Vec<SegItem> = opts.iter().map(|(k, l, on)| SegItem { key: (*k).into(), label: l.as_str().into(), count: *on as i32 }).collect();
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 11, cw: seg_width(&o), opts: o, ..Default::default() }
}

fn step(key: &str, title: &str, desc: &str, value: String) -> R {
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 2, value, cw: 170.0, ..Default::default() }
}

fn info(title: &str, desc: &str) -> R {
    R { title: title.into(), desc: desc.into(), kind: 3, ..Default::default() }
}

fn pill_width(label: &str) -> f32 {
    text_width(label, 13.0) * 1.08 + 36.0
}

fn button(key: &str, title: &str, desc: &str, label: &str) -> R {
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 4, value: label.into(), cw: pill_width(label), ..Default::default() }
}

fn danger(key: &str, title: &str, desc: &str, label: &str) -> R {
    R { kind: 8, ..button(key, title, desc, label) }
}

fn text_field(key: &str, title: &str, desc: &str, value: &str, hint: &str, cw: f32) -> R {
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 5, value: value.into(), hint: hint.into(), cw, ..Default::default() }
}

fn secret_field(key: &str, title: &str, desc: &str, hint: &str) -> R {
    R { extra: "secret".into(), ..text_field(key, title, desc, "", hint, 280.0) }
}

fn folder(key: &str, title: &str, desc: &str, pick: &str, reset: Option<&str>) -> R {
    let cw = pill_width(pick) + reset.map(|r| pill_width(r) + 8.0).unwrap_or(0.0);
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 6, value: pick.into(), extra: reset.unwrap_or("").into(), cw, ..Default::default() }
}

fn table(title: &str, desc: &str, lines: Vec<ListRow>) -> R {
    R { title: title.into(), desc: desc.into(), kind: 9, list: lines, key: "storage".into(), ..Default::default() }
}

fn line(title: &str, sub: &str, key: &str) -> ListRow {
    ListRow { title: title.into(), sub: sub.into(), key: key.into(), color: slint::Color::from_argb_u8(0, 0, 0, 0), extra: "".into() }
}

pub const ACCENTS: [&str; 9] = ["#ff8a4c", "#ff5f86", "#ffc552", "#8f7cff", "#5ab4ff", "#4fd6a0", "#2fd0d0", "#d6cfff", "#ff7a7a"];

fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    if h.len() != 6 || !h.is_ascii() {
        return None;
    }
    let p = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some((p(0)?, p(2)?, p(4)?))
}

/// "#RRGGBB" ya da "RRGGBB" → küçük harfli "#rrggbb"
pub fn normalize_hex(s: &str) -> Option<String> {
    let t = s.trim().trim_start_matches('#').to_lowercase();
    let h = format!("#{t}");
    rgb(&h).map(|_| h)
}

fn swatches(key: &str, title: &str, cur: &str) -> R {
    let list: Vec<ListRow> = ACCENTS
        .iter()
        .map(|c| {
            let (r, g, b) = rgb(c).unwrap_or((255, 138, 76));
            ListRow { title: "".into(), sub: "".into(), key: (*c).into(), color: slint::Color::from_rgb_u8(r, g, b), extra: if c.eq_ignore_ascii_case(cur) { "on".into() } else { "".into() } }
        })
        .collect();
    R { key: key.into(), title: title.into(), desc: "".into(), kind: 7, value: cur.into(), cw: ACCENTS.len() as f32 * 36.0 + 96.0, list, ..Default::default() }
}

fn actions(key: &str, title: &str, desc: &str, rows: Vec<ListRow>) -> R {
    R { key: key.into(), title: title.into(), desc: desc.into(), kind: 10, list: rows, ..Default::default() }
}

/// Ham satırı Slint satırına çevirir (ölçüler `layout_row`'dan)
fn finish(r: R, width: f32, y: f32) -> (SetRow, f32) {
    let g = layout_row(r.kind, &r.desc, r.cw, r.list.len(), width);
    let row = SetRow {
        key: r.key.into(),
        title: r.title.into(),
        desc: r.desc.into(),
        kind: r.kind,
        on: r.on,
        value: r.value.into(),
        opts: ModelRc::new(VecModel::from(r.opts)),
        list: ModelRc::new(VecModel::from(r.list)),
        extra: r.extra.into(),
        hint: r.hint.into(),
        y,
        h: g.h,
        hd: g.hd,
        dh: g.dh,
        cw: r.cw,
        st: g.st,
    };
    (row, g.h)
}

const TITLE_H: f32 = 30.0;
const GROUP_GAP: f32 = 24.0;

fn to_group(title: &str, rows: Vec<R>, width: f32, y: f32) -> SetGroup {
    let mut ry = 0.0;
    let out: Vec<SetRow> = rows
        .into_iter()
        .map(|r| {
            let (row, h) = finish(r, width, ry);
            ry += h;
            row
        })
        .collect();
    let h = ry + if title.is_empty() { 0.0 } else { TITLE_H };
    SetGroup { title: title.into(), rows: ModelRc::new(VecModel::from(out)), y, h }
}

// ---------------------------------------------------------------- veri önbelleği (arka planda yüklenenler)

#[derive(Clone, Default)]
pub struct JavaItem {
    pub major: u32,
    pub version: String,
    pub managed: bool,
}

#[derive(Clone, Default)]
pub struct Storage {
    pub total: u64,
    pub areas: Vec<(String, u64)>,
    pub packs: Vec<(String, u64)>,
}

#[derive(Clone, Default)]
pub struct Cache {
    java: Option<Vec<JavaItem>>,
    cache_size: Option<u64>,
    storage: Option<Storage>,
    cf_key: bool,
    has_lock: bool,
    all_packs: bool,
    last_inst: Option<(String, String)>,
    inst_count: usize,
    installing: Option<u32>,
}

thread_local! {
    static CACHE: RefCell<Cache> = RefCell::new(Cache::default());
    static LAST: RefCell<Settings> = RefCell::new(Settings::default());
    static TIMER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
}
static LIVE: AtomicBool = AtomicBool::new(false);

fn cache() -> Cache {
    CACHE.with(|c| c.borrow().clone())
}

fn with_cache<R>(f: impl FnOnce(&mut Cache) -> R) -> R {
    CACHE.with(|c| f(&mut c.borrow_mut()))
}

pub fn got_java(app: &App, list: Vec<west_core::java::JavaInstall>) {
    let items = list.into_iter().map(|j| JavaItem { major: j.major, version: j.version, managed: j.managed }).collect();
    with_cache(|c| {
        c.java = Some(items);
        c.installing = None;
    });
    repush(app);
}

pub fn got_storage(app: &App, cache_size: u64, st: Option<Storage>) {
    with_cache(|c| {
        c.cache_size = Some(cache_size);
        c.storage = st;
    });
    repush(app);
}

fn repush(app: &App) {
    // veri geç gelince açık sekme son bilinen ayarlarla yeniden çizilir
    let s = LAST.with(|l| l.borrow().clone());
    push(app, &s);
}

// ---------------------------------------------------------------- sekmeler

pub fn tabs() -> Vec<SegItem> {
    vec![
        seg("general", &tr("Genel")),
        seg("appearance", &tr("Görünüm")),
        seg("game", &tr("Oyun")),
        seg("perf", &tr("Performans")),
        seg("advanced", &tr("Gelişmiş")),
        seg("accounts", &tr("Hesaplar")),
        seg("about", &tr("Hakkında")),
    ]
}

/// Satırların durumunu belirleyen her şey
pub struct Ctx {
    pub s: Settings,
    pub pet: bool,
    pub sfx: bool,
    pub pro: bool,
    pub offline: String,
    pub sky: String,
    pub cache: Cache,
}

pub fn fmt_size(b: u64) -> String {
    let b = b as f64;
    if b >= 1e9 {
        format!("{:.1} GB", b / 1e9)
    } else if b >= 1e6 {
        format!("{:.0} MB", b / 1e6)
    } else if b >= 1e3 {
        format!("{:.0} KB", b / 1e3)
    } else {
        format!("{b:.0} B")
    }
}

fn area_label(key: &str) -> String {
    match key {
        "packs" => tr("Paketler"),
        "game" => tr("Oyun dosyaları"),
        "java" => tr("Java"),
        "backups" => tr("Yedekler"),
        "skins" => tr("Skinler"),
        "cache" => tr("Önbellek"),
        "trash" => tr("Çöp kutusu"),
        k => k.to_string(),
    }
}

fn res_key(s: &Settings) -> String {
    match s.game.resolution {
        Some((w, h)) => format!("{w}x{h}"),
        None => "auto".into(),
    }
}

const RES_PRESETS: [(u32, u32); 5] = [(854, 480), (1280, 720), (1600, 900), (1920, 1080), (2560, 1440)];

pub fn join_args(a: &[String]) -> String {
    a.iter().map(|x| if x.chars().any(char::is_whitespace) { format!("\"{x}\"") } else { x.clone() }).collect::<Vec<_>>().join(" ")
}

/// Tırnakları koruyarak argüman listesine çevirir (klasik arayüzdeki ayrıştırıcıyla aynı kural)
pub fn split_args(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut q, mut any) = (Vec::new(), String::new(), None::<char>, false);
    for c in s.chars() {
        if let Some(qc) = q {
            if c == qc {
                q = None;
            } else {
                cur.push(c);
            }
        } else if c == '"' || c == '\'' {
            q = Some(c);
            any = true;
        } else if c.is_whitespace() {
            if !cur.is_empty() || any {
                out.push(std::mem::take(&mut cur));
                any = false;
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() || any {
        out.push(cur);
    }
    out
}

pub fn build(tab: &str, c: &Ctx) -> Vec<(String, Vec<R>)> {
    let s = &c.s;
    let a = &s.accessibility;
    match tab {
        "appearance" => vec![(
            String::new(),
            vec![
                choice("sky", &tr("Gökyüzü"), &tr("Arka plandaki piksel gökyüzü. Otomatik, günün saatine göre değişir."), &c.sky, &[("auto", tr("Otomatik")), ("dusk", tr("Gün batımı")), ("night", tr("Gece")), ("dawn", tr("Şafak")), ("day", tr("Gündüz"))]),
                swatches("accent", &tr("Vurgu rengi"), &s.theme.accent),
                choice("density", &tr("Yoğunluk"), &tr("Kompakt daha çok şey sığdırır."), &s.theme.density, &[("compact", tr("Kompakt")), ("comfortable", tr("Geniş"))]),
                toggle("reduce_motion", &tr("Animasyonları azalt"), &tr("Geçişleri sadeleştirir; eski bilgisayarlarda daha akıcı."), s.theme.reduce_motion),
                toggle("cursor_trail", &tr("İmleç parçacıkları"), &tr("Fare geçtiği yerde sönen küçük, parlak pikseller bırakır."), s.theme.cursor_trail),
                choice("opacity", &tr("Yüzey opaklığı"), &tr("Kartların ve panellerin arkasının ne kadar dolu görüneceği."), &opacity_key(s.theme.opacity), &[("60", "%60".into()), ("75", "%75".into()), ("94", "%94".into()), ("100", "%100".into())]),
                toggle("ashi_pet", &tr("Ashi köşede otursun"), &tr("Ashi sol altta oturur; fareyle tutup kartların ve düğmelerin üstüne bırakabilirsin. Etrafa bakar, elma yer, uzun süre dokunmazsan uyur (tıklayınca uyanır)."), c.pet),
                toggle("ashi_sfx", &tr("Ashi sesleri"), &tr("Ashi zıplarken, elma yerken ya da korkarken küçük sesler çıkarır."), c.sfx),
            ],
        )],
        "game" => {
            let mut shared = vec![multi(
                "shared",
                &tr("Bütün paketlerde aynı"),
                &tr("Seçtiğin ayarlar her pakete taşınır: oyunda birini değiştirince öbür paketler de açılırken aynısını alır."),
                &[
                    ("keys", tr("Tuş atamaları"), s.shared_options.iter().any(|g| g == "keys")),
                    ("mouse", tr("Fare"), s.shared_options.iter().any(|g| g == "mouse")),
                    ("sound", tr("Ses"), s.shared_options.iter().any(|g| g == "sound")),
                    ("video", tr("Görüntü"), s.shared_options.iter().any(|g| g == "video")),
                    ("language", tr("Dil ve sohbet"), s.shared_options.iter().any(|g| g == "language")),
                ],
            )];
            if let (false, _, true) = (s.shared_options.is_empty(), &c.cache.last_inst, c.cache.inst_count > 1) {
                shared.push(button("sync_shared", &tr("Şimdi eşitle"), &tr("Bir paketin ayarlarını hemen bütün paketlere kopyala."), &tr("Hepsine uygula")));
            }
            let mut res: Vec<(String, String)> = vec![("auto".into(), tr("Otomatik"))];
            res.extend(RES_PRESETS.iter().map(|(w, h)| (format!("{w}x{h}"), format!("{w}×{h}"))));
            if let Some((w, h)) = s.game.resolution {
                if !RES_PRESETS.contains(&(w, h)) {
                    res.push((format!("{w}x{h}"), format!("{w}×{h}")));
                }
            }
            let res_opts: Vec<(&str, String)> = res.iter().map(|(k, l)| (k.as_str(), l.clone())).collect();
            let mem = match s.default_memory_mb {
                Some(m) => trf("{0} GB", &[&format!("{:.1}", m as f64 / 1024.0)]),
                None => tr("Otomatik"),
            };
            let mut java_rows: Vec<ListRow> = Vec::new();
            for (major, hint) in [(25u32, tr("26.x için")), (21, tr("1.20.5 ve üstü için")), (17, tr("1.18 – 1.20.4 için")), (8, tr("1.16.5 ve öncesi için"))] {
                let found = c.cache.java.as_ref().and_then(|l| l.iter().find(|j| j.major == major));
                let busy = c.cache.installing == Some(major);
                let (sub, extra) = match found {
                    Some(j) => (format!("{} · {}", j.version, if j.managed { tr("West Client kurdu") } else { tr("sistemde bulundu") }), String::new()),
                    None if c.cache.java.is_none() => (tr("Aranıyor…"), String::new()),
                    None => (hint, if busy { tr("Kuruluyor…") } else { tr("Kur") }),
                };
                let mut row = line(&format!("Java {major}"), &sub, &major.to_string());
                row.extra = if busy { "".into() } else { extra.into() };
                if busy {
                    row.sub = tr("Kuruluyor…").into();
                }
                java_rows.push(row);
            }
            let bdir = s.backup_dir.clone().unwrap_or_default();
            let reset_label = tr("Sıfırla");
            vec![
                (tr("Ortak oyun ayarları"), shared),
                (
                    tr("Varsayılanlar"),
                    vec![
                        choice("resolution", &tr("Pencere boyutu"), &tr("Instance'ın kendi ayarı yoksa oyun bu boyutta açılır."), &res_key(s), &res_opts),
                        toggle("fullscreen", &tr("Tam ekran başlat"), &tr("Oyun doğrudan tam ekran açılır (F11 ile değiştirilebilir)."), s.game.fullscreen),
                        toggle("companion", &tr("West Companion"), &tr("Oyun içi West menüsü (Sağ Shift), düzenlenebilir HUD ve FullBright. Fabric 26.2 ve 1.21.11."), s.companion_enabled),
                    ],
                ),
                (
                    tr("Dünya yedekleri"),
                    vec![
                        toggle("backup", &tr("Dünyaları yedekle"), &tr("Oyundan çıkınca dünyaların otomatik yedeklenir."), s.backup_on_exit),
                        toggle("cloud_backup", &tr("Buluta otomatik yedekle"), &tr("Oyundan çıkınca paketin ve o oturumda değişen dünyalar West hesabına da yedeklenir (dünya başına en fazla 50 MB, toplam 250 MB). West hesabına giriş gerekir."), s.cloud_backup_auto),
                        step("backup_keep", &tr("Saklanacak yedek"), &trf("Her dünya için en son {0} yedek tutulur; eskiler silinir.", &[&s.backup_keep]), s.backup_keep.to_string()),
                        folder("backup_dir", &tr("Yedek klasörü"), &if bdir.is_empty() { tr("Varsayılan (West Client veri klasörü)") } else { bdir.clone() }, &tr("Seç…"), if bdir.is_empty() { None } else { Some(reset_label.as_str()) }),
                    ],
                ),
                (
                    tr("Bellek"),
                    vec![
                        step("memory", &tr("Varsayılan bellek"), &tr("Instance'ın kendi ayarı yoksa kullanılır. Alt sınırın altına inince otomatik olur."), mem),
                        text_field("jvm_args", &tr("JVM argümanları"), &tr("Tüm instance'lara eklenir (ör. -XX:+UseZGC). Instance'ın kendi argümanları bunlardan sonra gelir."), &join_args(&s.game.jvm_args), "-XX:+UseZGC -Dfoo=bar", 340.0),
                    ],
                ),
                (
                    tr("Java"),
                    vec![
                        toggle("auto_java", &tr("Java'yı otomatik kur"), &tr("Her Minecraft sürümüne gereken Java kendiliğinden indirilir. Açık bırakman önerilir."), s.auto_java),
                        actions("java", &tr("Çalışma ortamları"), &tr("Sistemde bulunan ve West Client'ın kurduğu Java sürümleri."), java_rows),
                    ],
                ),
                (
                    tr("Komutlar"),
                    vec![
                        text_field("pre_launch", &tr("Başlatma öncesi komut"), &tr("Oyun açılmadan çalışır ve bitmesi beklenir; hata dönerse oyun açılmaz."), &s.game.pre_launch, "", 300.0),
                        text_field("post_exit", &tr("Oyun sonrası komut"), &tr("Oyun kapandıktan sonra çalışır."), &s.game.post_exit, "", 300.0),
                        text_field("wrapper", &tr("Sarmalayıcı komut"), &tr("Java'yı bu komutla başlatır (Linux'ta gamemoderun, prime-run, mangohud gibi)."), &s.game.wrapper, "gamemoderun", 300.0),
                    ],
                ),
            ]
        }
        "perf" => vec![
            (
                tr("Oyun içi"),
                vec![
                    toggle("west_menus", &tr("West menüleri"), &tr("Oyunda West ana menüsü, duraklatma menüsü ve West görünümlü ekranlar."), a.west_menus),
                    toggle("west_hud", &tr("West HUD"), &tr("FPS, tuşlar, koordinatlar gibi oyun içi öğeler."), a.west_hud),
                    toggle("game_anim", &tr("Menü animasyonları"), &tr("Oyun içi menü geçişleri."), a.game_animations),
                    toggle("smooth_font", &tr("Pürüzsüz yazı tipi"), &tr("Oyunda yumuşatılmış yazı."), a.smooth_font),
                    toggle("perf_mode", &tr("Performans modu"), &tr("Zayıf bilgisayarlar için sade ana menü ve hafifletmeler."), a.performance_mode),
                    toggle("low_gfx", &tr("Hafif grafik"), &tr("Parçacık, bulut, gölge ve görüş mesafesini azaltır."), a.low_graphics),
                ],
            ),
            (
                tr("Hızlandırma"),
                vec![
                    toggle("perf_mods", &tr("Optimizasyon modları"), &tr("Oynarken Sodium, Lithium, FerriteCore gibi uyumlu modları kurar."), a.perf_mods),
                    toggle("smart_boost", &tr("Akıllı hızlandırma"), &tr("Donanıma göre oyun ayarları, JVM bayrakları ve işlem önceliği (modsuz)."), a.smart_boost),
                    toggle("fast_start", &tr("Hızlı açılış"), &tr("Oyun ~2 sn önce açılır, ama oyun içi FPS belirgin düşer."), a.fast_start),
                ],
            ),
        ],
        "advanced" => {
            let ca = &c.cache;
            let cache_desc = match ca.cache_size {
                None => tr("Hesaplanıyor…"),
                Some(n) => trf("{0} · sürüm listeleri ve geçici indirmeler. Instance'ların ve oyun dosyaların etkilenmez.", &[&fmt_size(n)]),
            };
            let mut rows = vec![
                step("downloads", &tr("Aynı anda indirme"), &trf("{0} dosya. İnternetin yavaşsa düşür.", &[&s.max_concurrent_downloads]), s.max_concurrent_downloads.to_string()),
                secret_field("curseforge", &tr("CurseForge API anahtarı"), &if ca.cf_key { tr("Kayıtlı. Değiştirmek için yenisini yaz; silmek için alanı boş bırakıp Enter'a bas.") } else { tr("CurseForge'daki içerikleri aramak ve kurmak için. console.curseforge.com'dan ücretsiz alınır; yalnızca bu bilgisayarda saklanır.") }, &if ca.cf_key { tr("•••••••• (kayıtlı)") } else { tr("Anahtarı yapıştır") }),
                secret_field("launcher_pw", &tr("Launcher kilidi"), &if ca.has_lock { tr("Açık: West Client açılırken şifre soruyor.") } else { tr("Bilgisayarı başkasıyla paylaşıyorsan West Client açılırken şifre sorsun.") }, &if ca.has_lock { tr("Yeni şifre") } else { tr("En az 4 karakter") }),
                button("clear_cache", &tr("İndirme önbelleği"), &cache_desc, &tr("Temizle")),
                button("open_data", &tr("Veri klasörü"), &west_core::paths::Paths::default_root().display().to_string(), &tr("Aç")),
                text_field("discord_id", &tr("Discord uygulama kimliği"), &tr("Boş bırak: West Client'ın kendi Discord uygulaması kullanılır."), s.discord_client_id.as_deref().unwrap_or(""), &tr("Boş"), 240.0),
                danger("reset_settings", &tr("Ayarları sıfırla"), &tr("Tüm ayarları varsayılana döndürür. Dil korunur."), &tr("Sıfırla")),
            ];
            if ca.has_lock {
                if let Some(i) = rows.iter().position(|r| r.key.as_str() == "launcher_pw") {
                    rows.insert(i + 1, danger("lock_remove", &tr("Kilidi kaldır"), &tr("West Client açılırken artık şifre sormaz."), &tr("Kaldır")));
                }
            }
            let mut groups = vec![(String::new(), std::mem::take(&mut rows))];
            let mut st_rows = Vec::new();
            match &ca.storage {
                None => st_rows.push(info(&tr("Depolama"), &tr("Hesaplanıyor…"))),
                Some(st) => {
                    let areas: Vec<ListRow> = st.areas.iter().filter(|(_, n)| *n > 0).map(|(k, n)| line(&area_label(k), &fmt_size(*n), "")).collect();
                    st_rows.push(table(&tr("Depolama"), &trf("Toplam {0}", &[&fmt_size(st.total)]), areas));
                    let take = if ca.all_packs { st.packs.len() } else { st.packs.len().min(6) };
                    let mut packs: Vec<ListRow> = st.packs.iter().take(take).map(|(n, sz)| line(n, &fmt_size(*sz), "")).collect();
                    if st.packs.len() > 6 {
                        packs.push(line(&if ca.all_packs { tr("Daha az göster") } else { trf("Hepsini göster ({0})", &[&st.packs.len()]) }, "", "more"));
                    }
                    if !packs.is_empty() {
                        st_rows.push(table(&tr("Paketler boyuta göre"), &tr("En çok yer kaplayandan başlayarak"), packs));
                    }
                }
            }
            groups.push((tr("Depolama"), st_rows));
            groups
        }
        "accounts" => vec![(
            tr("Microsoft girişi"),
            vec![
                text_field("azure_id", &tr("Azure uygulama kimliği"), &tr("Kendi Microsoft (Azure) uygulamanla giriş yapmak istersen kimliğini yaz. Boş bırakırsan West Client'ın kendi kimliği kullanılır."), s.microsoft_client_id.as_deref().unwrap_or(""), &tr("Boş"), 300.0),
                button("azure_help", &tr("Rehber"), &tr("Azure'da uygulama kaydetmenin adımları."), &tr("Aç")),
            ],
        )],
        "about" => vec![
            (
                tr("West Client (Rust sürümü)"),
                vec![
                    info(&trf("Sürüm {0}", &[&env!("CARGO_PKG_VERSION")]), &tr("Slint ile Rust'ta baştan yazıldı. Veriler klasik sürümle ortak.")),
                    R { extra: "primary".into(), ..button("check_update", &tr("Güncellemeleri denetle"), &tr("Yeni sürüm var mı bakar; sonuç sağ alttaki durum kutusunda görünür."), &tr("Denetle")) },
                    toggle("auto_update", &tr("Otomatik indir"), &tr("Yeni sürümü arka planda indirir; kurmadan önce yine sorar."), s.auto_update),
                ],
            ),
            (tr("Launcher sürümü"), vec![button("switch_classic", &tr("Klasik sürüme geç"), &tr("Eski (Tauri) West Client'ı açar. Paketlerin, hesapların ve ayarların aynı kalır."), &tr("Klasik sürüme geç"))]),
            (tr("Veri"), vec![info(&tr("Veri klasörü"), &west_core::paths::Paths::default_root().display().to_string())]),
        ],
        _ => vec![
            (
                String::new(),
                vec![
                    choice("language", &tr("Dil"), &tr("Arayüz dili. Değiştirince metinler hemen yenilenir; oyun içi West menüleri bir sonraki açılışta bu dilde olur."), &s.language, &[("tr", "Türkçe".into()), ("en", "English".into()), ("de", "Deutsch".into())]),
                    choice("start_page", &tr("Açılış sayfası"), &tr("West Client açılınca ilk gösterilen sayfa."), &s.start_page, &[("/", tr("Ana sayfa")), ("/library", tr("Kütüphane")), ("/browse", tr("Keşfet"))]),
                    toggle("notifications", &tr("Masaüstü bildirimleri"), &tr("İndirme bitince, oyun çökünce ya da paketin yeni sürümü çıkınca haber ver."), s.notifications),
                    choice("launch_behavior", &tr("Oyun açılınca launcher"), &tr("Gizle seçilirse oyun kapanınca West Client kendiliğinden geri gelir."), &s.launch_behavior, &[("keep", tr("Açık kalsın")), ("minimize", tr("Küçült")), ("hide", tr("Gizle"))]),
                ],
            ),
            (
                tr("Oyuncu"),
                vec![
                    text_field("offline_name", &tr("Offline kullanıcı adı"), &tr("Microsoft hesabı olmadan oynarken görünen isim."), &c.offline, "Player", 220.0),
                    toggle("discord", &tr("Discord'da göster"), &tr("Arkadaşların ne oynadığını Discord profilinde görür."), s.discord_rpc),
                    toggle("discord_join", &tr("\"Birlikte oyna\" düğmesi"), &tr("Oynarken Discord profilinde bir düğme çıkar; arkadaşın tıklayınca aynı paketi kurar ve aynı sunucuya katılır. Paketin mod listesi ve sunucu adresi bunun için 7 günlük bir davetle paylaşılır."), s.discord_join),
                    toggle("music", &tr("Arka plan müziği"), &tr("West'e özel sakin bir müzik. Launcher açıkken ve oyunun menülerinde çalar."), s.music),
                    toggle("music_in_game", &tr("Oyun içinde de çal"), &tr("Dünyadayken Minecraft'ın kendi müziğinin yerine West müziği çalar. Ses düzeyi: Minecraft → Müzik."), s.music_in_game),
                ],
            ),
            (
                tr("Galeri"),
                vec![toggle("photo_pro", &tr("Photoshop modu (WestPhoto)"), &tr("Ekran görüntüsü düzenleyicisi katmanlar, maskeler, seçimler, fırçalar, eğriler, filtreler ve serbest dönüştürmeyle tam bir görüntü düzenleyici olarak açılır."), c.pro)],
            ),
            (tr("Launcher sürümü"), vec![button("switch_classic", &tr("Klasik sürüme geç"), &tr("Eski (Tauri) West Client'ı açar. Paketlerin, hesapların ve ayarların aynı kalır."), &tr("Klasik sürüme geç"))]),
            (
                tr("Yardım"),
                vec![
                    button("tour", &tr("Tanıtım turu"), &tr("Ashi uygulamayı baştan gezdirsin."), &tr("Turu başlat")),
                    button("wizard", &tr("Kurulum sihirbazı"), &tr("İlk açılıştaki hesap ve aktarım adımlarını yeniden gösterir."), &tr("Sihirbazı aç")),
                ],
            ),
        ],
    }
}

// ---------------------------------------------------------------- değişiklikleri uygulama

/// Ayar anahtarına göre `Settings`'i değiştirir. Settings dışı anahtarlar (Ashi, WestPhoto, çevrimdışı ad…) çağıranda işlenir.
pub fn apply(s: &mut Settings, key: &str, val: Option<&str>, delta: i32) {
    let flip = |b: &mut bool| *b = !*b;
    match key {
        "fullscreen" => flip(&mut s.game.fullscreen),
        "companion" => flip(&mut s.companion_enabled),
        "backup" => flip(&mut s.backup_on_exit),
        "cloud_backup" => flip(&mut s.cloud_backup_auto),
        "auto_java" => flip(&mut s.auto_java),
        "west_menus" => flip(&mut s.accessibility.west_menus),
        "west_hud" => flip(&mut s.accessibility.west_hud),
        "game_anim" => flip(&mut s.accessibility.game_animations),
        "smooth_font" => flip(&mut s.accessibility.smooth_font),
        "perf_mode" => flip(&mut s.accessibility.performance_mode),
        "low_gfx" => flip(&mut s.accessibility.low_graphics),
        "perf_mods" => flip(&mut s.accessibility.perf_mods),
        "smart_boost" => flip(&mut s.accessibility.smart_boost),
        "fast_start" => flip(&mut s.accessibility.fast_start),
        "auto_update" => flip(&mut s.auto_update),
        "notifications" => flip(&mut s.notifications),
        "discord" => flip(&mut s.discord_rpc),
        "discord_join" => flip(&mut s.discord_join),
        "music" => flip(&mut s.music),
        "music_in_game" => flip(&mut s.music_in_game),
        "reduce_motion" => flip(&mut s.theme.reduce_motion),
        "cursor_trail" => flip(&mut s.theme.cursor_trail),
        "opacity" => {
            if let Some(v) = val.and_then(|v| v.parse::<u32>().ok()).filter(|v| (60..=100).contains(v)) {
                s.theme.opacity = v as f32 / 100.0
            }
        }
        "language" => {
            if let Some(v) = val {
                s.language = v.into()
            }
        }
        "start_page" => {
            if let Some(v) = val {
                s.start_page = v.into()
            }
        }
        "launch_behavior" => {
            if let Some(v) = val {
                s.launch_behavior = v.into()
            }
        }
        "density" => {
            if let Some(v) = val.filter(|v| ["compact", "comfortable"].contains(v)) {
                s.theme.density = v.into()
            }
        }
        "accent" => {
            if let Some(h) = val.and_then(normalize_hex) {
                s.theme.accent = h
            }
        }
        "resolution" => {
            s.game.resolution = val.and_then(|v| {
                let (w, h) = v.split_once('x')?;
                let (w, h): (u32, u32) = (w.trim().parse().ok()?, h.trim().parse().ok()?);
                // 0 ya da saçma büyük boyut geçersiz sayılır (alan boş bırakılırsa otomatik çözünürlük)
                (1..=16384).contains(&w).then_some(())?;
                (1..=16384).contains(&h).then_some((w, h))
            })
        }
        "shared" => {
            if let Some(g) = val {
                if let Some(i) = s.shared_options.iter().position(|x| x == g) {
                    s.shared_options.remove(i);
                } else if west_core::sharedopts::GROUPS.contains(&g) {
                    s.shared_options.push(g.into());
                }
            }
        }
        "backup_dir" => s.backup_dir = val.filter(|v| !v.is_empty()).map(String::from),
        "jvm_args" => s.game.jvm_args = split_args(val.unwrap_or("")),
        "pre_launch" => s.game.pre_launch = val.unwrap_or("").trim().into(),
        "post_exit" => s.game.post_exit = val.unwrap_or("").trim().into(),
        "wrapper" => s.game.wrapper = val.unwrap_or("").trim().into(),
        "discord_id" => s.discord_client_id = val.map(str::trim).filter(|v| !v.is_empty()).map(String::from),
        "azure_id" => s.microsoft_client_id = val.map(str::trim).filter(|v| !v.is_empty()).map(String::from),
        "backup_keep" => s.backup_keep = (s.backup_keep as i32 + delta).clamp(1, 50) as usize,
        "downloads" => s.max_concurrent_downloads = (s.max_concurrent_downloads as i32 + delta * 2).clamp(2, 64) as usize,
        "memory" => {
            let cur = s.default_memory_mb.unwrap_or(0) as i32;
            let n = (cur + delta * 512).clamp(0, 32768);
            s.default_memory_mb = if n < 1024 { if delta > 0 { Some(1024) } else { None } } else { Some(n as u32) };
        }
        _ => {}
    }
}

fn load_settings(svc: &Option<Services>) -> Settings {
    svc.as_ref().map(|h| h.settings()).unwrap_or_default()
}

fn ctx(app: &App, s: &Settings) -> Ctx {
    let ashi = app.global::<crate::AshiState>();
    Ctx { s: s.clone(), pet: ashi.get_pet_enabled(), sfx: ashi.get_sfx(), pro: crate::photo::pro_enabled(), offline: offline_name(), sky: sky_mode(), cache: cache() }
}

pub fn offline_name() -> String {
    crate::prefs::get::<String>("offline.name").unwrap_or_else(|| "Player".into())
}

fn sky_mode() -> String {
    crate::prefs::get::<String>("ui.sky").unwrap_or_else(|| "auto".into())
}

/// Ayarlar sayfası çizilmeden önce açık sekmenin gruplarını yeniden kurar
pub fn push(app: &App, s: &Settings) {
    LAST.with(|l| *l.borrow_mut() = s.clone());
    let st = app.global::<SettingsState>();
    let tab = st.get_tab().to_string();
    st.set_tabs(ModelRc::new(VecModel::from(tabs())));
    let width = st.get_width().max(300.0);
    let mut y = 0.0;
    let groups: Vec<SetGroup> = build(&tab, &ctx(app, s))
        .into_iter()
        .map(|(title, rows)| {
            let g = to_group(&title, rows, width, y);
            y += g.h + GROUP_GAP;
            g
        })
        .collect();
    st.set_groups(ModelRc::new(VecModel::from(groups)));
}

/// Sekmeye girince gereken verileri arka planda yükler
fn load_for_tab(app: &App, svc: &Option<Services>, tab: &str) {
    let Some(h) = svc else { return };
    match tab {
        "game" => {
            h.load_java();
            with_cache(|c| {
                c.last_inst = h.last_played();
                c.inst_count = h.instance_count();
            });
        }
        "advanced" => {
            h.load_storage();
            with_cache(|c| {
                c.cf_key = h.cf_key_set();
                c.has_lock = h.lock_set();
            });
        }
        "accounts" => h.load_west(),
        _ => {}
    }
    let _ = app;
}

/// Kilit durumu dışarıdan değişti (şifre sıfırlandı)
pub fn lock_changed(has: bool) {
    with_cache(|c| c.has_lock = has);
}

fn switch_classic(app: &App) {
    // Yan yana kurulu klasik (Tauri) launcher'ı aç, bunu kapat
    let me = std::env::current_exe().unwrap_or_default();
    let name = if cfg!(windows) { "west-launcher.exe" } else { "west-launcher" };
    let other = me.with_file_name(name);
    if other.exists() && std::process::Command::new(other).spawn().is_ok() {
        let _ = slint::quit_event_loop();
    } else {
        tracing::warn!("klasik sürüm bu uygulamanın yanında kurulu değil");
        crate::ui_util::toast(app, "error", &tr("Klasik sürüm bu uygulamanın yanında kurulu değil"));
    }
}

fn save(svc: &Option<Services>, s: &Settings) {
    if let Some(h) = svc {
        h.save_settings(s.clone());
    }
}

/// Tema değişikliği ya da dil değişikliğinden sonra her şeyi yeniden uygular
fn after_change(app: &App, s: &Settings) {
    apply_theme(app, s);
    push(app, s);
}

pub fn wire(app: &App, svc: Option<Services>) {
    LIVE.store(svc.is_some(), Ordering::Relaxed);
    let st = app.global::<SettingsState>();
    let s0 = load_settings(&svc);
    crate::i18n::apply_lang(&s0.language);
    apply_theme(app, &s0);
    if let Some(h) = &svc {
        with_cache(|c| {
            c.cf_key = h.cf_key_set();
            c.has_lock = h.lock_set();
        });
    }
    push(app, &s0);

    // Ayar değiştirici: anahtar + değer → Settings
    let mutate = {
        let (weak, svc) = (app.as_weak(), svc.clone());
        move |key: String, val: Option<String>, d: i32, repaint: bool| {
            let Some(a) = weak.upgrade() else { return };
            let mut s = load_settings(&svc);
            match key.as_str() {
                "ashi_pet" => {
                    let g = a.global::<crate::AshiState>();
                    g.set_pet_enabled(!g.get_pet_enabled());
                }
                "ashi_sfx" => {
                    let g = a.global::<crate::AshiState>();
                    g.set_sfx(!g.get_sfx());
                }
                "photo_pro" => crate::photo::set_pro_enabled(!crate::photo::pro_enabled()),
                "sky" => {
                    if let Some(v) = &val {
                        crate::prefs::set("ui.sky", v);
                    }
                }
                "offline_name" => {
                    let n: String = val.as_deref().unwrap_or("").trim().chars().filter(|c| !c.is_control()).take(16).collect();
                    crate::prefs::set("offline.name", &if n.is_empty() { "Player".to_string() } else { n });
                }
                "curseforge" => {
                    if let Some(h) = &svc {
                        let v = val.as_deref().unwrap_or("").trim().to_string();
                        // boş alan, anahtar kayıtlı değilken bir şey yapmaz; kayıtlıyken siler (açıklamada yazıyor)
                        if !v.is_empty() || cache().cf_key {
                            let has = h.set_curseforge(v);
                            with_cache(|c| c.cf_key = has);
                        }
                    }
                }
                "launcher_pw" => {
                    if let Some(h) = &svc {
                        let v = val.as_deref().unwrap_or("").to_string();
                        if !v.is_empty() {
                            let has = crate::lock::apply_setting(&a, h, Some(v));
                            with_cache(|c| c.has_lock = has);
                            push(&a, &s);
                        }
                    }
                    return;
                }
                "accent" if val.as_deref().and_then(normalize_hex).is_none() => {
                    // geçersiz renk yazıldı: yok say, alanı eski değerle yeniden çiz
                    push(&a, &s);
                    return;
                }
                _ => apply(&mut s, &key, val.as_deref(), d),
            }
            save(&svc, &s);
            if key == "language" {
                crate::i18n::apply_lang(&s.language);
                crate::refresh_all(&a);
            }
            if repaint {
                after_change(&a, &s);
            }
        }
    };
    {
        let m = mutate.clone();
        st.on_toggle(move |k| m(k.to_string(), None, 0, true));
        let m = mutate.clone();
        st.on_choose(move |k, v| m(k.to_string(), Some(v.to_string()), 0, true));
        let m = mutate.clone();
        st.on_step(move |k, d| m(k.to_string(), None, d, true));
        // metin alanları: odak kaybında kaydedilir; satırları yeniden kurmak başka alana geçişi bozacağından çizim yenilenmez
        let m = mutate;
        st.on_text(move |k, v| {
            let repaint = matches!(k.as_str(), "accent" | "curseforge" | "offline_name");
            let m2 = &m;
            m2(k.to_string(), Some(v.to_string()), 0, repaint);
        });
    }
    {
        let (weak, svc_t) = (app.as_weak(), svc.clone());
        st.on_tab_changed(move || {
            if let Some(a) = weak.upgrade() {
                let tab = a.global::<SettingsState>().get_tab().to_string();
                load_for_tab(&a, &svc_t, &tab);
                push(&a, &load_settings(&svc_t));
            }
        });
        let (weak, svc) = (app.as_weak(), svc.clone());
        st.on_width_changed(move || {
            if let Some(a) = weak.upgrade() {
                push(&a, &load_settings(&svc));
            }
        });
    }
    {
        let (weak, svc_a) = (app.as_weak(), svc.clone());
        st.on_action(move |key, val| {
            let Some(a) = weak.upgrade() else { return };
            on_action(&a, &svc_a, key.as_str(), val.as_str());
        });
        let svc2 = svc.clone();
        st.on_west_login(move |e, p| {
            if let Some(h) = &svc2 {
                if !e.trim().is_empty() && !p.is_empty() {
                    h.west_login(e.trim().to_string(), p.to_string());
                }
            }
        });
        let svc2 = svc.clone();
        st.on_west_logout(move || {
            if let Some(h) = &svc2 {
                h.west_logout();
            }
        });
    }
    let weak = app.as_weak();
    app.on_switch_classic(move || {
        if let Some(a) = weak.upgrade() {
            switch_classic(&a);
        }
    });
    // "Otomatik" gökyüzü günün saatine göre değişir; on dakikada bir bakmak yeter
    if svc.is_some() {
        let weak = app.as_weak();
        let t = slint::Timer::default();
        t.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(600), move || {
            if let Some(a) = weak.upgrade() {
                apply_sky(&a);
            }
        });
        TIMER.with(|c| *c.borrow_mut() = Some(t));
    }
}

fn on_action(app: &App, svc: &Option<Services>, key: &str, val: &str) {
    match key {
        "check_update" => crate::update::open(app),
        "switch_classic" => switch_classic(app),
        "tour" => crate::onboarding::start_tour(app),
        "wizard" => crate::onboarding::start_wizard(app),
        "open_data" => crate::platform::open_path(&west_core::paths::Paths::default_root()),
        "azure_help" => crate::platform::open_url("https://learn.microsoft.com/entra/identity-platform/quickstart-register-app"),
        "backup_dir" => {
            if val == "reset" {
                let mut s = load_settings(svc);
                apply(&mut s, "backup_dir", None, 0);
                save(svc, &s);
                push(app, &s);
            } else {
                let (weak, svc) = (app.as_weak(), svc.clone());
                crate::ui_util::pick_folder(move |p| {
                    let (Some(a), Some(p)) = (weak.upgrade(), p) else { return };
                    let mut s = load_settings(&svc);
                    apply(&mut s, "backup_dir", Some(&p.display().to_string()), 0);
                    save(&svc, &s);
                    push(&a, &s);
                });
            }
        }
        "storage" => {
            with_cache(|c| c.all_packs = !c.all_packs);
            push(app, &load_settings(svc));
        }
        "java" => {
            if let (Some(h), Ok(major)) = (svc, val.parse::<u32>()) {
                with_cache(|c| c.installing = Some(major));
                h.install_java(major);
                push(app, &load_settings(svc));
            }
        }
        "lock_remove" => {
            if let Some(h) = svc {
                let has = crate::lock::apply_setting(app, h, None);
                with_cache(|c| c.has_lock = has);
                push(app, &load_settings(svc));
            }
        }
        "clear_cache" => {
            if let Some(h) = svc {
                h.clear_cache();
            }
        }
        "sync_shared" => {
            let Some(h) = svc.clone() else { return };
            let groups = load_settings(svc).shared_options;
            let last = cache().last_inst.map(|(id, _)| id).unwrap_or_default();
            let mut items: Vec<(String, String, String)> = app.get_instances().iter().map(|i| (i.id.to_string(), i.name.to_string(), i.meta.to_string())).collect();
            items.sort_by_key(|(id, _, _)| *id != last); // en son oynanan başta
            let names = items.clone();
            let weak = app.as_weak();
            crate::instance_ops::open_pick_loading(app, &tr("Hangi paketin ayarları?"), move |_a, id| {
                let (Some(a), Some((_, name, _))) = (weak.upgrade(), names.iter().find(|(i, _, _)| *i == id).cloned()) else { return };
                let (h, groups) = (h.clone(), groups.clone());
                crate::ui_util::confirm(&a, &tr("Ayarlar bütün paketlere yazılsın mı?"), &trf("\"{0}\" paketindeki seçili ayarlar bütün paketlere yazılsın mı? Açık oyunlar atlanır.", &[&name]), &tr("Uygula"), false, move |yes| {
                    if yes {
                        h.copy_options(id, groups);
                    }
                });
            });
            crate::instance_ops::fill_pick(app, items.into_iter().map(|(key, label, sub)| crate::instance_ops::Pick { key, label, sub }).collect());
        }
        "reset_settings" => {
            let (weak, svc) = (app.as_weak(), svc.clone());
            crate::ui_util::confirm(app, &tr("Ayarlar sıfırlansın mı?"), &tr("Tüm ayarlar varsayılana döner. Dil korunur."), &tr("Sıfırla"), true, move |yes| {
                let (true, Some(a)) = (yes, weak.upgrade()) else { return };
                let s = match &svc {
                    Some(h) => match h.reset_settings() {
                        Ok(s) => s,
                        Err(e) => return crate::ui_util::toast(&a, "error", &e),
                    },
                    None => Settings::default(),
                };
                crate::prefs::set("ui.sky", &"auto".to_string());
                after_change(&a, &s);
                crate::ui_util::toast(&a, "ok", &tr("Ayarlar sıfırlandı"));
            });
        }
        _ => {}
    }
}

// ---------------------------------------------------------------- görünüm

/// Gökyüzü paleti: 4 gradyan rengi + güneş/ay renkleri
fn sky_palette(mode: &str) -> ([u32; 4], [u32; 3]) {
    match mode {
        "night" => ([0x0a0a22, 0x15153f, 0x2a2a66, 0x4a4a8c], [0xe6ebff, 0xaab6ee, 0x8f9cff00]),
        "dawn" => ([0x1a1a46, 0x4a3a7a, 0xd0709a, 0xffc890], [0xfff0c8, 0xffc08a, 0xff9a6a00]),
        "day" => ([0x1f4a8c, 0x3a78c8, 0x6aa8e0, 0xb4daf2], [0xffffff, 0xfff0b0, 0xffe08a00]),
        _ => ([0x14123a, 0x2a2468, 0x8a4a72, 0xf0a070], [0xffd9a0, 0xffb070, 0xff8a4c00]),
    }
}

/// "auto" günün saatine göre bir kipe çözülür; başsız önizlemede hep gün batımı
pub fn resolve_sky(mode: &str, hour: u32, live: bool) -> &'static str {
    match mode {
        "night" => "night",
        "dawn" => "dawn",
        "day" => "day",
        "dusk" => "dusk",
        _ if !live => "dusk",
        _ => match hour {
            5..=8 => "dawn",
            9..=16 => "day",
            17..=20 => "dusk",
            _ => "night",
        },
    }
}

fn argb(v: u32, with_alpha: bool) -> slint::Color {
    if with_alpha {
        slint::Color::from_argb_u8((v & 0xff) as u8, (v >> 24) as u8, (v >> 16) as u8, (v >> 8) as u8)
    } else {
        slint::Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
}

fn apply_sky(app: &App) {
    use chrono::Timelike as _;
    let mode = resolve_sky(&sky_mode(), chrono::Local::now().hour(), LIVE.load(Ordering::Relaxed));
    let (sky, sun) = sky_palette(mode);
    let u = app.global::<Ufuk>();
    u.set_sky_0(argb(sky[0], false));
    u.set_sky_1(argb(sky[1], false));
    u.set_sky_2(argb(sky[2], false));
    u.set_sky_3(argb(sky[3], false));
    u.set_sun_a(argb(sun[0], false));
    u.set_sun_b(argb(sun[1], false));
    // üçüncü renk saydam uca gider: RGB + %0 alfa
    u.set_sun_c(slint::Color::from_argb_u8(0, (sun[2] >> 16) as u8, (sun[2] >> 8) as u8, 0));
}

fn mix(c: (u8, u8, u8), to: u8, t: f32) -> (u8, u8, u8) {
    let f = |a: u8| (a as f32 + (to as f32 - a as f32) * t).round() as u8;
    (f(c.0), f(c.1), f(c.2))
}

/// Vurgu rengi için üzerindeki yazının rengi: açık renklerde koyu, koyu renklerde beyaz
pub fn on_accent(c: (u8, u8, u8)) -> (u8, u8, u8) {
    let lum = 0.299 * c.0 as f32 + 0.587 * c.1 as f32 + 0.114 * c.2 as f32;
    if lum > 140.0 { (0x24, 0x0e, 0x08) } else { (255, 255, 255) }
}

/// Kayıtlı opaklığa en yakın seçenek anahtarı
fn opacity_key(o: f32) -> String {
    let p = (o * 100.0).round() as i32;
    ["60", "75", "94", "100"].iter().min_by_key(|k| (k.parse::<i32>().unwrap_or(0) - p).abs()).unwrap_or(&"94").to_string()
}

/// Yüzey rengi: opaklık 0.94 iken özgün alfa (0xbd), sınırlar 0.6..1.0
pub fn glass_alpha(opacity: f32) -> u8 {
    (opacity.clamp(0.6, 1.0) / 0.94 * 189.0).round().min(235.0) as u8
}

/// Vurgu rengi, yoğunluk, animasyon azaltma ve gökyüzünü `Ufuk`'a uygular
pub fn apply_theme(app: &App, s: &Settings) {
    let u = app.global::<Ufuk>();
    let acc = rgb(&s.theme.accent).unwrap_or((255, 138, 76));
    let hov = mix(acc, 255, 0.18);
    let on = on_accent(acc);
    u.set_accent(slint::Color::from_rgb_u8(acc.0, acc.1, acc.2));
    u.set_accent_hover(slint::Color::from_rgb_u8(hov.0, hov.1, hov.2));
    u.set_on_accent(slint::Color::from_rgb_u8(on.0, on.1, on.2));
    let roomy = s.theme.density == "comfortable";
    u.set_radius(if roomy { 20.0 } else { 16.0 });
    u.set_radius_sm(if roomy { 14.0 } else { 12.0 });
    u.set_quick(if s.theme.reduce_motion { 0i64 } else { 140i64 });
    u.set_glass(slint::Color::from_argb_u8(glass_alpha(s.theme.opacity), 0x0f, 0x0e, 0x28));
    crate::trail::set_enabled(app, s.theme.cursor_trail);
    apply_sky(app);
}

pub fn demo(_app: &App) {}

/// `WEST_TAB=<sekme>` ile ayar sekmesi önizlemesi; arka plan verileri örnek değerle doldurulur
pub fn shot(app: &App, tab: &str) {
    with_cache(|c| {
        c.java = Some(vec![JavaItem { major: 21, version: "21.0.4".into(), managed: true }, JavaItem { major: 17, version: "17.0.12".into(), managed: false }]);
        c.cache_size = Some(184_000_000);
        c.cf_key = true;
        c.last_inst = Some(("a".into(), "Survival 1.21".into()));
        c.inst_count = 3;
        c.storage = Some(Storage {
            total: 6_400_000_000,
            areas: vec![("packs".into(), 3_100_000_000), ("game".into(), 1_800_000_000), ("java".into(), 640_000_000), ("backups".into(), 520_000_000), ("cache".into(), 184_000_000), ("trash".into(), 0)],
            packs: (1..=8).map(|i| (format!("Paket {i}"), 900_000_000 / i)).collect(),
        });
    });
    let st = app.global::<SettingsState>();
    st.set_tab(tab.into());
    if tab == "accounts" {
        st.set_west_state(1);
    }
    push(app, &Default::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolution_rejects_zero_and_garbage() {
        let mut s = Settings::default();
        apply(&mut s, "resolution", Some("1280x720"), 0);
        assert_eq!(s.game.resolution, Some((1280, 720)));
        for bad in ["0x720", "1280x0", "0x0", "axb", "99999x10", ""] {
            apply(&mut s, "resolution", Some(bad), 0);
            assert_eq!(s.game.resolution, None, "{bad}");
        }
    }

    const LONG: &str = "Oyundan çıkınca paketin ve o oturumda değişen dünyalar West hesabına da yedeklenir (dünya başına en fazla 50 MB, toplam 250 MB). West hesabına giriş gerekir.";

    #[test]
    fn empty_text_has_no_lines_and_short_text_one() {
        assert_eq!(wrap_lines("", 12.0, 400.0), 0);
        assert_eq!(wrap_lines("Kısa açıklama.", 12.0, 400.0), 1);
    }

    #[test]
    fn narrower_width_never_gives_fewer_lines() {
        let mut prev = 0;
        for w in (150..=900).rev().step_by(25) {
            let n = wrap_lines(LONG, 12.0, w as f32);
            assert!(n >= prev, "{w}px: {n} < {prev}");
            prev = n;
        }
        assert!(wrap_lines(LONG, 12.0, 300.0) >= 3);
    }

    #[test]
    fn explicit_newlines_start_new_lines() {
        assert_eq!(wrap_lines("a\nb\nc", 12.0, 500.0), 3);
    }

    #[test]
    fn long_single_word_is_split() {
        assert!(wrap_lines(&"x".repeat(200), 12.0, 200.0) >= 6);
    }

    #[test]
    fn row_height_covers_description() {
        // geniş pencere: denetim yanda, 1 satır → en az 56
        let g = layout_row(0, "Kısa.", 50.0, 0, 900.0);
        assert!(!g.st);
        assert_eq!(g.h, 60.0);
        // başlık dışında açıklama yok → alt sınır
        assert_eq!(layout_row(0, "", 50.0, 0, 900.0).h, 56.0);
        // uzun açıklama daralınca yükselir ve açıklamadan taşmaz
        let wide = layout_row(0, LONG, 50.0, 0, 900.0);
        let narrow = layout_row(0, LONG, 50.0, 0, 520.0);
        assert!(narrow.h > wide.h);
        assert!(narrow.hd >= 44.0 + narrow.dh);
    }

    #[test]
    fn wide_control_stacks_under_description() {
        let g = layout_row(1, "Arayüz dili.", 520.0, 0, 640.0);
        assert!(g.st);
        assert_eq!(g.h, g.hd + 2.0 + 36.0 + 12.0);
        let side = layout_row(1, "Arayüz dili.", 200.0, 0, 900.0);
        assert!(!side.st);
    }

    #[test]
    fn list_rows_add_height() {
        let base = layout_row(9, "Toplam 3 GB", 0.0, 0, 800.0).h;
        assert_eq!(layout_row(9, "Toplam 3 GB", 0.0, 4, 800.0).h, base + 4.0 * LIST_ROW_H);
        let b10 = layout_row(10, "", 0.0, 0, 800.0).h;
        assert_eq!(layout_row(10, "", 0.0, 3, 800.0).h, b10 + 3.0 * ACTION_ROW_H);
    }

    #[test]
    fn hex_and_args() {
        assert_eq!(normalize_hex("FF8A4C").as_deref(), Some("#ff8a4c"));
        assert_eq!(normalize_hex(" #ABCDEF ").as_deref(), Some("#abcdef"));
        assert!(normalize_hex("#12345").is_none());
        assert!(normalize_hex("zzzzzz").is_none());
        assert_eq!(split_args("-Xmx2G \"-Dname=a b\" 'x y'"), vec!["-Xmx2G", "-Dname=a b", "x y"]);
        assert_eq!(join_args(&split_args("-a \"b c\"")), "-a \"b c\"");
    }

    #[test]
    fn apply_updates_settings() {
        let mut s = Settings::default();
        apply(&mut s, "resolution", Some("1280x720"), 0);
        assert_eq!(s.game.resolution, Some((1280, 720)));
        apply(&mut s, "resolution", Some("auto"), 0);
        assert_eq!(s.game.resolution, None);
        apply(&mut s, "shared", Some("keys"), 0);
        apply(&mut s, "shared", Some("bogus"), 0);
        assert_eq!(s.shared_options, vec!["keys"]);
        apply(&mut s, "shared", Some("keys"), 0);
        assert!(s.shared_options.is_empty());
        apply(&mut s, "accent", Some("not-a-color"), 0);
        assert_eq!(s.theme.accent, "#ff8a4c");
        apply(&mut s, "accent", Some("5ab4ff"), 0);
        assert_eq!(s.theme.accent, "#5ab4ff");
        apply(&mut s, "discord_id", Some("  "), 0);
        assert!(s.discord_client_id.is_none());
        apply(&mut s, "reduce_motion", None, 0);
        assert!(s.theme.reduce_motion);
        apply(&mut s, "backup_keep", None, 100);
        assert_eq!(s.backup_keep, 50);
    }

    #[test]
    fn sky_modes() {
        assert_eq!(resolve_sky("auto", 12, true), "day");
        assert_eq!(resolve_sky("auto", 23, true), "night");
        assert_eq!(resolve_sky("auto", 12, false), "dusk");
        assert_eq!(resolve_sky("dawn", 12, true), "dawn");
        assert_eq!(on_accent((255, 138, 76)), (0x24, 0x0e, 0x08));
        assert_eq!(on_accent((20, 20, 60)), (255, 255, 255));
    }

    #[test]
    fn every_tab_builds_without_empty_titles() {
        let c = Ctx { s: Settings::default(), pet: true, sfx: true, pro: false, offline: "Player".into(), sky: "auto".into(), cache: Cache::default() };
        for t in tabs() {
            let groups = build(&t.key, &c);
            assert!(!groups.is_empty(), "{}", t.key);
            for (_, rows) in groups {
                for r in rows {
                    assert!(!r.title.is_empty() || r.kind == 3, "{}: boş başlık", t.key);
                }
            }
        }
    }
}
