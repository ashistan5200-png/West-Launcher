//! Komut paleti ve genel kısayollar (CommandPalette.tsx portu).
//! Tuş yönlendirme sırası: palet açıksa palet → WestPhoto açıksa `photo::key` → ışık kutusu açıksa `gallery::key`
//! → skin editörü açıksa `skinedit::key` → tur açıksa tur → genel kısayollar (Ctrl+K, Ctrl+N, Ctrl+, F5).
//! Arama: kendi puanlayıcımız (`fuzzy`): harf sadeleştirme, baştan > sözcük başı > içinde > harf sırası.

use crate::i18n::{tr, trf};
use crate::{App, ConfirmState, LightboxState, MainState, PalRow, PaletteState, PhotoState, Services, SettingsState, SkinEditState, TourState, WizardState};
use slint::{ComponentHandle, Model, ModelRc, VecModel};
use std::cell::RefCell;

// ───────────────────────── puanlayıcı ─────────────────────────

pub mod fuzzy {
    /// Tek harfi sadeleştirir (küçük harf, şapkasız); uzunluğu değişebilir (ß → ss)
    fn fold_char(c: char, out: &mut Vec<char>) {
        let m: &str = match c {
            'ı' | 'İ' | 'I' => "i",
            'ş' | 'Ş' => "s",
            'ğ' | 'Ğ' => "g",
            'ü' | 'Ü' => "u",
            'ö' | 'Ö' => "o",
            'ç' | 'Ç' => "c",
            'ß' => "ss",
            'æ' | 'Æ' => "ae",
            'œ' | 'Œ' => "oe",
            _ => {
                for l in c.to_lowercase() {
                    out.push(match l {
                        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
                        'ć' | 'ĉ' | 'č' | 'ċ' => 'c',
                        'ď' | 'đ' => 'd',
                        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
                        'ĝ' | 'ġ' | 'ģ' => 'g',
                        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
                        'ĺ' | 'ļ' | 'ľ' | 'ł' => 'l',
                        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
                        'ò' | 'ó' | 'ô' | 'õ' | 'ø' | 'ō' | 'ŏ' | 'ő' => 'o',
                        'ŕ' | 'ŗ' | 'ř' => 'r',
                        'ś' | 'ŝ' | 'š' => 's',
                        'ţ' | 'ť' | 'ŧ' => 't',
                        'ù' | 'ú' | 'û' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
                        'ý' | 'ÿ' | 'ŷ' => 'y',
                        'ź' | 'ż' | 'ž' => 'z',
                        x => x,
                    });
                }
                return;
            }
        };
        out.extend(m.chars());
    }

    /// Sadeleştirilmiş harfler ve her birinin özgün metindeki harf sırası
    pub fn fold_map(s: &str) -> (Vec<char>, Vec<usize>) {
        let (mut f, mut map) = (Vec::new(), Vec::new());
        for (i, c) in s.chars().enumerate() {
            let before = f.len();
            fold_char(c, &mut f);
            map.extend(std::iter::repeat(i).take(f.len() - before));
        }
        (f, map)
    }

    pub fn fold(s: &str) -> String {
        fold_map(s).0.into_iter().collect()
    }

    fn word_start(t: &[char], i: usize) -> bool {
        i == 0 || matches!(t[i - 1], ' ' | '\t' | '-' | '_' | '/' | '.' | ':' | '·' | '(')
    }

    fn find(f: &[char], q: &[char], from: usize) -> Option<usize> {
        if q.is_empty() || f.len() < q.len() {
            return None;
        }
        (from..=f.len() - q.len()).find(|&i| f[i..i + q.len()] == *q)
    }

    /// Tek sözcüğü metinde arar: baştan > sözcük başı > içinde > harf sırası
    fn score_token(q: &[char], f: &[char]) -> Option<(f32, Vec<usize>)> {
        if q.is_empty() {
            return Some((0.0, vec![]));
        }
        let span = |from: usize| (from..from + q.len()).collect::<Vec<_>>();
        if f.starts_with(q) {
            return Some((100.0 + if f.len() == q.len() { 30.0 } else { 0.0 }, span(0)));
        }
        let first = find(f, q, 0);
        let mut idx = first;
        while let Some(i) = idx {
            if i > 0 && word_start(f, i) {
                return Some((80.0 - i.min(20) as f32 * 0.2, span(i)));
            }
            idx = find(f, q, i + 1);
        }
        // Tek harf yalnızca baştan/sözcük başından eşleşir: "a" her şeyin içinde geçer
        if q.len() < 2 {
            return None;
        }
        if let Some(i) = first.filter(|&i| i > 0) {
            return Some((55.0 - i.min(30) as f32 * 0.3, span(i)));
        }
        // Harf sırası: "hk26" → "Hayatta Kalma 26.2"
        let (mut at, mut j, mut gaps, mut starts) = (Vec::<usize>::new(), 0usize, 0i32, 0i32);
        for (i, ch) in f.iter().enumerate() {
            if j >= q.len() {
                break;
            }
            if *ch == q[j] {
                if at.last().is_some_and(|&l| i != l + 1) {
                    gaps += 1;
                }
                if word_start(f, i) {
                    starts += 1;
                }
                at.push(i);
                j += 1;
            }
        }
        if j < q.len() {
            return None;
        }
        // Çok dağınık eşleşmeler gürültüdür
        if gaps as f32 > (1.0f32).max(q.len() as f32 / 2.0) && starts < q.len() as i32 - 1 {
            return None;
        }
        Some((30.0 + starts as f32 * 6.0 - gaps as f32 * 3.0, at))
    }

    /// Sorguyu (birden çok sözcük olabilir) başlık ve anahtar sözcüklerle eşleştirir; uymazsa None.
    /// Dönen aralıklar başlığın harf sırasında [başlangıç, bitiş).
    pub fn matches(query: &str, title: &str, keywords: &str) -> Option<(f32, Vec<(usize, usize)>)> {
        let q = fold(query);
        let tokens: Vec<Vec<char>> = q.split_whitespace().map(|t| t.chars().collect()).collect();
        if tokens.is_empty() {
            return Some((0.0, vec![]));
        }
        let (f, map) = fold_map(title);
        let kw: Vec<char> = fold(keywords).chars().collect();
        let mut score = 0.0f32;
        let mut hit = std::collections::BTreeSet::new();
        for t in &tokens {
            let in_title = score_token(t, &f);
            let in_kw = if kw.is_empty() { None } else { score_token(t, &kw) };
            if in_title.is_none() && in_kw.is_none() {
                return None;
            }
            let a = in_title.as_ref().map_or(-1.0, |x| x.0);
            let b = in_kw.as_ref().map_or(-1.0, |x| x.0 * 0.7);
            if a >= b {
                if let Some((s, at)) = in_title {
                    score += s;
                    hit.extend(at);
                }
            } else {
                score += b;
            }
        }
        let whole: Vec<char> = q.trim().chars().collect();
        if f.starts_with(&whole) {
            score += 20.0;
        }
        score /= tokens.len() as f32;
        let mut ranges: Vec<(usize, usize)> = Vec::new();
        for i in hit {
            let o = map[i];
            match ranges.last_mut() {
                Some(l) if o <= l.1 => l.1 = l.1.max(o + 1),
                _ => ranges.push((o, o + 1)),
            }
        }
        Some((score, ranges))
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn folds_turkish_and_german() {
            assert_eq!(fold("İstanbul ŞEHİR Größe"), "istanbul sehir grosse");
            assert_eq!(fold("ığüöç"), "iguoc");
        }

        #[test]
        fn prefix_beats_word_start_beats_inside_beats_subsequence() {
            let p = matches("sod", "Sodium", "").unwrap().0;
            let w = matches("sod", "Mod Sodium", "").unwrap().0;
            let i = matches("odi", "Sodium", "").unwrap().0;
            let s = matches("soi", "Sodium", "").unwrap().0;
            assert!(p > w && w > i && i > s, "{p} {w} {i} {s}");
        }

        #[test]
        fn non_matches_are_none() {
            assert!(matches("xyz", "Sodium", "").is_none());
            assert!(matches("a", "Hayatta", "").is_none(), "tek harf ortadan eşleşmez");
        }

        #[test]
        fn accent_insensitive_and_multi_token() {
            assert!(matches("sehir", "Şehir Ayarları", "").is_some());
            assert!(matches("ayar seh", "Şehir Ayarları", "").is_some());
            assert!(matches("ayar zzz", "Şehir Ayarları", "").is_none());
        }

        #[test]
        fn keywords_match_but_weaker() {
            let t = matches("java", "Bellek", "java jvm").unwrap().0;
            let title = matches("java", "Java", "").unwrap().0;
            assert!(title > t);
            assert!(matches("hk26", "Hayatta Kalma 26.2", "").is_some());
        }

        #[test]
        fn segments_cover_every_range() {
            assert_eq!(crate::palette::segments("Yeni instance", &[(0, 2), (5, 6)]), vec![("Ye".to_string(), true), ("ni ".to_string(), false), ("i".to_string(), true), ("nstance".to_string(), false)]);
            assert_eq!(crate::palette::segments("abc", &[]), vec![("abc".to_string(), false)]);
            assert_eq!(crate::palette::segments("abc", &[(0, 3)]), vec![("abc".to_string(), true)]);
        }

        #[test]
        fn ranges_point_at_original_letters() {
            let (_, r) = matches("sod", "Mod Sodium", "").unwrap();
            assert_eq!(r, vec![(4, 7)]);
            let (_, r) = matches("sehir", "Şehir", "").unwrap();
            assert_eq!(r, vec![(0, 5)]);
        }
    }
}

// ───────────────────────── komutlar ─────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Group {
    Recent,
    Quick,
    Instances,
    Pages,
    Actions,
    Settings,
    More,
}

impl Group {
    fn label(self) -> String {
        tr(match self {
            Group::Recent => "Son kullanılanlar",
            Group::Quick => "Hızlı başlat",
            Group::Instances => "Instance'lar",
            Group::Pages => "Sayfalar",
            Group::Actions => "Eylemler",
            Group::Settings => "Ayarlar",
            Group::More => "Daha fazla ara",
        })
    }
    fn boost(self) -> f32 {
        match self {
            Group::Instances => 4.0,
            Group::Pages => 3.0,
            _ => 0.0,
        }
    }
    /// Aramada her bölümden en fazla bu kadar sonuç
    fn limit(self) -> usize {
        match self {
            Group::Recent | Group::Quick | Group::Actions => 4,
            Group::Instances => 6,
            Group::Pages | Group::Settings => 5,
            Group::More => 2,
        }
    }
}

#[derive(Clone, Debug)]
enum Act {
    Page(i32),
    Tab(&'static str),
    Play(String),
    Open(String),
    Modal(i32),
    Update,
    DataFolder,
    Classic,
    Tour,
    Wizard,
    Browse(String),
    Servers(String),
}

#[derive(Clone)]
struct Cmd {
    id: String,
    group: Group,
    title: String,
    hint: String,
    keywords: String,
    icon: &'static str,
    verb: String,
    run: Act,
    /// Ctrl+Enter: ikinci eylem (etiket, eylem)
    alt: Option<(String, Act)>,
}

#[derive(Default)]
struct Pal {
    cmds: Vec<Cmd>,
    /// Görünen satırlar
    rows: Vec<Cmd>,
}

thread_local! {
    static PAL: RefCell<Pal> = RefCell::new(Pal::default());
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
}

// tr-keys-begin
// "Oyna" "Aç" "Git" "Çalıştır" "Ara" "Aç" "Kopyala"
// tr-keys-end
fn cmd(id: &str, group: Group, title: String, icon: &'static str, verb: &str, run: Act) -> Cmd {
    Cmd { id: id.into(), group, title, hint: String::new(), keywords: String::new(), icon, verb: tr(verb), run, alt: None }
}

fn kw(mut c: Cmd, k: &str) -> Cmd {
    c.keywords = k.into();
    c
}

/// Ayar satırları: (başlık, sekme, anahtar sözcükler)
// tr-keys-begin 0
const SETTINGS: &[(&str, &str, &str)] = &[
    ("Dil", "general", "language lang sprache turkce english deutsch"),
    ("Açılış sayfası", "general", "baslangic start page startseite"),
    ("Bildirimler", "general", "notifications benachrichtigungen"),
    ("Discord", "general", "rpc presence"),
    ("Gökyüzü", "appearance", "tema theme sky himmel"),
    ("Vurgu rengi", "appearance", "accent renk color farbe"),
    ("Animasyonları azalt", "appearance", "reduce motion animation"),
    ("Bellek", "game", "ram memory speicher jvm"),
    ("Java", "game", "runtime jre jdk"),
    ("Pencere boyutu", "game", "resolution cozunurluk window fenster"),
    ("Dünya yedekleri", "game", "backup yedek sicherung"),
    ("Performans", "perf", "fps performance leistung"),
    ("İndirme önbelleği", "advanced", "cache temizle clear"),
    ("Depolama", "advanced", "storage disk speicher"),
    ("CurseForge API anahtarı", "advanced", "curseforge key anahtar"),
    ("Hesaplar", "accounts", "microsoft offline account konto"),
    ("Hakkında", "about", "surum version about"),
];
// tr-keys-end

fn build_cmds(app: &App) -> Vec<Cmd> {
    let mut v: Vec<Cmd> = Vec::new();
    // Instance'lar: kütüphane yüklüyse oradan, yoksa ana sayfadan
    let mut items: Vec<_> = app.get_lib_items().iter().collect();
    if items.is_empty() {
        items = app.get_instances().iter().collect();
    }
    for i in items {
        let id = i.id.to_string();
        let mut c = cmd(&format!("inst:{id}"), Group::Instances, i.name.to_string(), "box", "Oyna", Act::Play(id.clone()));
        c.hint = format!("{} {}", i.loader, i.mc).trim().to_string();
        c.alt = Some((tr("Aç"), Act::Open(id)));
        v.push(c);
    }
    // tr-keys-begin 1
    let pages = [
        ("home", "Ana sayfa", "home", 0, "home baslangic"),
        ("library", "Kütüphane", "library", 1, "instance paket bibliothek"),
        ("browse", "Keşfet", "compass", 2, "mod modrinth ara browse entdecken"),
        ("servers", "Sunucular", "server", 3, "server multiplayer"),
        ("skins", "Skinler", "user", 4, "skin kostum"),
        ("gallery", "Galeri", "image", 5, "screenshot ekran goruntusu fotograf galerie"),
        ("news", "Haberler", "newspaper", 6, "news haber neuigkeiten"),
        ("settings", "Ayarlar", "settings", 7, "settings einstellungen"),
    ];
    // tr-keys-end
    for (id, t, icon, idx, k) in pages {
        v.push(kw(cmd(&format!("page:{id}"), Group::Pages, tr(t), icon, "Git", Act::Page(idx)), k));
    }
    for (t, tab, k) in SETTINGS {
        let mut c = kw(cmd(&format!("set:{t}"), Group::Settings, tr(t), "settings", "Git", Act::Tab(tab)), k);
        c.hint = tr("Ayarlar");
        v.push(c);
    }
    // tr-keys-begin 1
    let actions: [(&str, &str, &'static str, Act, &str); 8] = [
        ("new", "Yeni instance oluştur", "plus", Act::Modal(1), "olustur create neu"),
        ("import", "Başka launcher'dan aktar", "download", Act::Modal(3), "import tasi aktar"),
        ("trash", "Çöp Kutusu", "trash", Act::Modal(2), "sil geri yukle papierkorb"),
        ("update", "Güncellemeleri denetle", "refresh", Act::Update, "update surum aktualisieren"),
        ("data", "Veri klasörünü aç", "folder", Act::DataFolder, "klasor folder ordner"),
        ("classic", "Klasik sürüme geç", "external-link", Act::Classic, "eski tauri classic"),
        ("tour", "Tanıtım turunu başlat", "sparkles", Act::Tour, "ashi gezdir tour rundgang"),
        ("wizard", "Kurulum sihirbazını aç", "wand", Act::Wizard, "setup sihirbaz assistent"),
    ];
    // tr-keys-end
    for (id, t, icon, act, k) in actions {
        v.push(kw(cmd(&format!("act:{id}"), Group::Actions, tr(t), icon, "Çalıştır", act), k));
    }
    v
}

fn more_rows(q: &str) -> Vec<Cmd> {
    vec![
        cmd("more:browse", Group::More, trf("Keşfet'te ara: “{0}”", &[&q]), "compass", "Ara", Act::Browse(q.into())),
        cmd("more:servers", Group::More, trf("Sunucularda ara: “{0}”", &[&q]), "globe", "Ara", Act::Servers(q.into())),
    ]
}

fn recent() -> Vec<String> {
    crate::prefs::get::<Vec<String>>("palette.recent").unwrap_or_default()
}

fn remember(id: &str) {
    let mut r = recent();
    r.retain(|x| x != id);
    r.insert(0, id.to_string());
    r.truncate(8);
    crate::prefs::set("palette.recent", &r);
}

/// Sorguya göre satırları sıralar: (komut, vurgulanacak aralıklar, bölüm başlığı mı)
fn rank(cmds: &[Cmd], query: &str, recent_ids: &[String]) -> Vec<(Cmd, Vec<(usize, usize)>, bool)> {
    let q = query.trim();
    let mut out: Vec<(Cmd, Vec<(usize, usize)>, bool)> = Vec::new();
    let mut push = |items: Vec<(Cmd, Vec<(usize, usize)>)>| {
        for (n, (c, r)) in items.into_iter().enumerate() {
            out.push((c, r, n == 0));
        }
    };
    if q.is_empty() {
        let recents: Vec<Cmd> = recent_ids.iter().filter_map(|id| cmds.iter().find(|c| &c.id == id)).take(Group::Recent.limit()).cloned().map(|mut c| {
            c.group = Group::Recent;
            c
        }).collect();
        let used: Vec<String> = recents.iter().map(|c| c.id.clone()).collect();
        let pick = |g: Group, n: usize| -> Vec<(Cmd, Vec<(usize, usize)>)> {
            cmds.iter().filter(|c| c.group == g && !used.contains(&c.id)).take(n).cloned().map(|c| (c, vec![])).collect()
        };
        push(recents.into_iter().map(|c| (c, vec![])).collect());
        push(pick(Group::Instances, 4).into_iter().map(|(mut c, r)| {
            c.group = Group::Quick;
            (c, r)
        }).collect());
        push(pick(Group::Pages, 20));
        push(pick(Group::Actions, 5));
        return out;
    }
    let mut scored: Vec<(f32, Cmd, Vec<(usize, usize)>)> = Vec::new();
    for c in cmds {
        let extra = format!("{} {}", c.keywords, c.hint);
        if let Some((s, r)) = fuzzy::matches(q, &c.title, &extra) {
            let bonus = c.group.boost() + if recent_ids.contains(&c.id) { 6.0 } else { 0.0 };
            scored.push((s + bonus, c.clone(), r));
        }
    }
    scored.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut groups: Vec<(Group, Vec<(f32, Cmd, Vec<(usize, usize)>)>)> = Vec::new();
    for s in scored {
        let g = s.1.group;
        match groups.iter_mut().find(|x| x.0 == g) {
            Some(x) => {
                if x.1.len() < g.limit() {
                    x.1.push(s);
                }
            }
            None => groups.push((g, vec![s])),
        }
    }
    // Bölümler en iyi sonucuna göre sıralanır: en uygun sonuç hep en üstte
    groups.sort_by(|a, b| b.1[0].0.total_cmp(&a.1[0].0));
    for (_, items) in groups {
        push(items.into_iter().map(|(_, c, r)| (c, r)).collect());
    }
    push(more_rows(q).into_iter().map(|c| (c, vec![])).collect());
    out
}

// ───────────────────────── arayüz ─────────────────────────

const ROW_H: f32 = 44.0;
const HEAD_H: f32 = 26.0;
const PAD: f32 = 6.0;
const VIEW_MAX: f32 = 400.0;

/// Başlığı eşleşen ve eşleşmeyen parçalara böler (birden çok aralık olabilir)
pub(crate) fn segments(title: &str, ranges: &[(usize, usize)]) -> Vec<(String, bool)> {
    let ch: Vec<char> = title.chars().collect();
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut at = 0;
    for &(a, b) in ranges {
        if a < at || a >= b || b > ch.len() {
            continue;
        }
        if a > at {
            out.push((ch[at..a].iter().collect(), false));
        }
        out.push((ch[a..b].iter().collect(), true));
        at = b;
    }
    if at < ch.len() {
        out.push((ch[at..].iter().collect(), false));
    }
    out
}

fn refresh(app: &App) {
    let st = app.global::<PaletteState>();
    let query = st.get_query().to_string();
    let ranked = PAL.with(|p| rank(&p.borrow().cmds, &query, &recent()));
    let rows: Vec<PalRow> = ranked
        .iter()
        .map(|(c, r, head)| {
            let segs: Vec<crate::PalSeg> = segments(&c.title, r).into_iter().map(|(t, hit)| crate::PalSeg { text: t.into(), hit }).collect();
            PalRow { head: if *head { c.group.label().into() } else { "".into() }, segs: ModelRc::new(VecModel::from(segs)), hint: c.hint.clone().into(), icon: c.icon.into(), verb: c.verb.clone().into() }
        })
        .collect();
    PAL.with(|p| p.borrow_mut().rows = ranked.into_iter().map(|(c, _, _)| c).collect());
    st.set_rows(ModelRc::new(VecModel::from(rows)));
    set_active(app, 0);
    st.set_scroll_y(0.0);
}

fn current(app: &App) -> Option<Cmd> {
    let i = app.global::<PaletteState>().get_active();
    PAL.with(|p| {
        let p = p.borrow();
        p.rows.get(i as usize).cloned()
    })
}

fn set_active(app: &App, i: i32) {
    let st = app.global::<PaletteState>();
    st.set_active(i);
    let alt = current(app).and_then(|c| c.alt.map(|a| a.0)).unwrap_or_default();
    st.set_alt_verb(alt.into());
    // seçili satır görünür kalsın
    let rows = st.get_rows();
    let (mut y, mut top, mut h) = (PAD, 0.0f32, ROW_H);
    for (n, r) in rows.iter().enumerate() {
        if !r.head.is_empty() {
            y += HEAD_H;
        }
        if n as i32 == i {
            top = y - if r.head.is_empty() { 0.0 } else { HEAD_H };
            h = ROW_H + if r.head.is_empty() { 0.0 } else { HEAD_H };
        }
        y += ROW_H;
    }
    let total = y + PAD;
    let view = total.min(VIEW_MAX).max(60.0);
    let cur = -st.get_scroll_y();
    let mut want = cur;
    if top < cur {
        want = if i == 0 { 0.0 } else { top };
    } else if top + h + PAD > cur + view {
        want = top + h + PAD - view;
    }
    if (want - cur).abs() > 0.5 {
        st.set_scroll_y(-want);
    }
}

/// Paleti açar; `query` doluysa aramaya yazılmış gelir
pub fn open(app: &App, query: &str) {
    if app.global::<WizardState>().get_open() || app.global::<TourState>().get_open() || app.global::<ConfirmState>().get_open() || app.get_modal() != 0 {
        return;
    }
    let cmds = build_cmds(app);
    PAL.with(|p| *p.borrow_mut() = Pal { cmds, rows: vec![] });
    let st = app.global::<PaletteState>();
    st.set_query(query.into());
    refresh(app);
    st.set_open(true);
}

fn close(app: &App) {
    app.global::<PaletteState>().set_open(false);
    app.global::<MainState>().invoke_refocus();
}

fn run(app: &App, i: i32, alt: bool) {
    app.global::<PaletteState>().set_active(i);
    let Some(c) = current(app) else { return };
    close(app);
    if !c.id.starts_with("more:") {
        remember(&c.id);
    }
    let act = match (&c.alt, alt) {
        (Some((_, a)), true) => a.clone(),
        _ => c.run.clone(),
    };
    exec(app, act);
}

fn exec(app: &App, act: Act) {
    match act {
        Act::Page(i) => app.set_page(i),
        Act::Tab(t) => {
            app.set_page(7);
            let st = app.global::<SettingsState>();
            st.set_tab(t.into());
            st.invoke_tab_changed();
        }
        Act::Play(id) => {
            if crate::host::is_running(&id) {
                crate::ui_util::toast(app, "info", &tr("Oyun zaten çalışıyor"));
            } else {
                app.invoke_play(id.into());
            }
        }
        Act::Open(id) => app.invoke_open_instance(id.into()),
        Act::Modal(m) => {
            app.invoke_modal_open(m);
        }
        Act::Update => crate::update::open(app),
        Act::DataFolder => crate::platform::open_path(&west_core::paths::Paths::default_root()),
        Act::Classic => app.invoke_switch_classic(),
        Act::Tour => crate::onboarding::start_tour(app),
        Act::Wizard => crate::onboarding::start_wizard(app),
        Act::Browse(q) => {
            app.set_br_query(q.into());
            app.set_br_page(1);
            app.set_page(2);
            app.invoke_br_search();
        }
        Act::Servers(q) => {
            app.set_srv_query(q.into());
            app.set_page(3);
            app.invoke_srv_changed();
        }
    }
}

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc);
    let st = app.global::<PaletteState>();
    let weak = app.as_weak();
    st.on_key(move |text, ctrl, shift| {
        let Some(a) = weak.upgrade() else { return false };
        key(&a, text.as_str(), ctrl, shift)
    });
    let weak = app.as_weak();
    st.on_key_up(move |text| {
        if let Some(a) = weak.upgrade() {
            if text.as_str() == " " && a.global::<PhotoState>().get_open() {
                crate::photo::key_up(&a, text.as_str());
            }
        }
    });
    let weak = app.as_weak();
    st.on_query_changed(move || {
        if let Some(a) = weak.upgrade() {
            refresh(&a);
        }
    });
    let weak = app.as_weak();
    st.on_run(move |i, alt| {
        if let Some(a) = weak.upgrade() {
            run(&a, i, alt);
        }
    });
    let weak = app.as_weak();
    st.on_close(move || {
        if let Some(a) = weak.upgrade() {
            close(&a);
        }
    });
}

pub fn demo(_app: &App) {}

/// `WEST_OVERLAY=palette`: örnek komutlarla açık palet; arama `WEST_QUERY` (varsayılan "sod")
pub fn shot(app: &App, _overlay: &str) {
    let q = std::env::var("WEST_QUERY").unwrap_or_else(|_| "sod".into());
    let mk = |id: &str, name: &str, mc: &str| crate::InstanceItem { id: id.into(), name: name.into(), mc: mc.into(), loader: "Fabric".into(), ..Default::default() };
    // Vurgunun görülebilmesi için örnek bir instance daha
    let mut items: Vec<_> = app.get_lib_items().iter().collect();
    items.push(mk("sodium-demo", "Sodium Denemesi", "1.21.4"));
    app.set_lib_items(ModelRc::new(VecModel::from(items)));
    open(app, &q);
}

// ───────────────────────── tuşlar ─────────────────────────

/// Kök tuş işleyicisi; true = tuş tüketildi
pub fn key(app: &App, text: &str, ctrl: bool, shift: bool) -> bool {
    // Kilit ve onay penceresi her şeyin üstündedir: arkadaki hiçbir şeye tuş gitmez
    if app.global::<crate::LockState>().get_open() {
        return false;
    }
    if app.global::<ConfirmState>().get_open() {
        if text == "\u{1b}" {
            app.global::<ConfirmState>().set_open(false);
            app.global::<ConfirmState>().invoke_answered(false);
            return true;
        }
        return false;
    }
    if app.global::<PaletteState>().get_open() {
        return palette_key(app, text, ctrl, shift);
    }
    if app.global::<PhotoState>().get_open() {
        return crate::photo::key(app, text, ctrl, shift);
    }
    if app.global::<LightboxState>().get_open() {
        return crate::gallery::key(app, text, ctrl, shift);
    }
    if app.global::<SkinEditState>().get_open() {
        return crate::skinedit::key(app, text, ctrl, shift);
    }
    if app.global::<TourState>().get_open() {
        return crate::onboarding::tour_key(app, text);
    }
    if app.global::<crate::SolverState>().get_open() {
        // çözücü penceresi: Esc kapatır (meşgulken kapanmaz)
        let sv = app.global::<crate::SolverState>();
        if text == "\u{1b}" && !sv.get_busy() && !sv.get_conf_busy() {
            sv.invoke_act("close".into());
        }
        return text == "\u{1b}";
    }
    if app.global::<crate::AshiState>().get_guide_open() {
        // Ashi rehberi: Esc geç, sağ/Enter ileri, sol geri
        let st = app.global::<crate::AshiState>();
        match text {
            "\u{1b}" => st.invoke_guide_act("close".into()),
            "\u{f703}" | "\n" | "\r" => st.invoke_guide_act("next".into()),
            "\u{f702}" => st.invoke_guide_act("back".into()),
            _ => return false,
        }
        return true;
    }
    if app.global::<WizardState>().get_open() {
        return false;
    }
    if let Some(consumed) = dialog_key(app, text) {
        return consumed;
    }
    global_key(app, text, ctrl, shift)
}

/// Pencere ya da iletişim kutusu açıkken tuşlar arkadaki sayfaya gitmez; Esc yalnızca en üsttekini kapatır.
/// None: açık bir pencere yok.
fn dialog_key(app: &App, text: &str) -> Option<bool> {
    use crate::{InstDlgState, InviteState, PickerState, ProjectState, UpdateState};
    let esc = text == "\u{1b}";
    let (inv, upd) = (app.global::<InviteState>(), app.global::<UpdateState>());
    let (prj, pick, dlg) = (app.global::<ProjectState>(), app.global::<PickerState>(), app.global::<InstDlgState>());
    // yığındaki sıra (üstten alta): güncelleme, davet, proje, kurulum seçici, paket pencereleri, modal
    if upd.get_open() {
        if esc {
            upd.invoke_later();
        }
        return Some(esc);
    }
    if inv.get_open() {
        if esc && !inv.get_busy() {
            inv.invoke_cancel();
        }
        return Some(esc);
    }
    if prj.get_open() {
        if esc {
            prj.invoke_close();
        }
        return Some(esc);
    }
    if pick.get_open() {
        if esc {
            pick.invoke_cancelled();
        }
        return Some(esc);
    }
    if dlg.get_open() || dlg.get_menu_open() {
        if esc {
            if dlg.get_open() {
                dlg.invoke_cancelled();
            } else {
                dlg.set_menu_open(false);
            }
        }
        return Some(esc);
    }
    if app.get_modal() != 0 {
        if esc {
            app.set_modal(0);
        }
        return Some(esc);
    }
    None
}

fn is_ctrl(text: &str, ctrl: bool, ch: char, code: &str) -> bool {
    text == code || (ctrl && text.chars().count() == 1 && text.chars().next().is_some_and(|c| c.eq_ignore_ascii_case(&ch)))
}

fn palette_key(app: &App, text: &str, ctrl: bool, _shift: bool) -> bool {
    let st = app.global::<PaletteState>();
    let n = st.get_rows().row_count() as i32;
    let a = st.get_active();
    if text == "\u{1b}" || is_ctrl(text, ctrl, 'k', "\u{b}") {
        close(app);
        return true;
    }
    if n == 0 {
        return text == "\u{f700}" || text == "\u{f701}" || text == "\n" || text == "\r";
    }
    match text {
        "\u{f701}" => set_active(app, (a + 1) % n),
        "\u{f700}" => set_active(app, (a - 1 + n) % n),
        "\u{f72d}" => set_active(app, (a + 6).min(n - 1)),
        "\u{f72c}" => set_active(app, (a - 6).max(0)),
        "\n" | "\r" => run(app, a, ctrl),
        t if is_ctrl(t, ctrl, 'n', "\u{e}") => set_active(app, (a + 1) % n),
        t if is_ctrl(t, ctrl, 'p', "\u{10}") => set_active(app, (a - 1 + n) % n),
        _ => return false,
    }
    true
}

fn global_key(app: &App, text: &str, ctrl: bool, _shift: bool) -> bool {
    let busy = app.get_modal() != 0 || app.global::<ConfirmState>().get_open();
    if is_ctrl(text, ctrl, 'k', "\u{b}") {
        if !busy {
            open(app, "");
        }
        return true;
    }
    if is_ctrl(text, ctrl, 'n', "\u{e}") {
        if !busy {
            exec(app, Act::Modal(1));
        }
        return true;
    }
    if ctrl && text == "," {
        if !busy {
            app.set_page(7);
        }
        return true;
    }
    if text == "\u{f708}" {
        crate::reload(app);
        crate::refresh_all(app);
        return true;
    }
    false
}
