//! Ayarlar sayfası: sekmeler, gruplar, anahtarlar; değişiklik anında diske yazılır

use slint::ComponentHandle as _;
use crate::{App, SegItem, SetGroup, SetRow, Services};
use slint::{ModelRc, VecModel};
use west_core::settings::Settings;

fn seg(k: &str, l: &str) -> SegItem {
    SegItem { key: k.into(), label: l.into(), count: -1 }
}

fn toggle(key: &str, title: &str, desc: &str, on: bool) -> SetRow {
    SetRow { key: key.into(), title: title.into(), desc: desc.into(), kind: 0, on, value: "".into(), opts: ModelRc::default() }
}

fn choice(key: &str, title: &str, desc: &str, value: &str, opts: &[(&str, &str)]) -> SetRow {
    let o: Vec<SegItem> = opts.iter().map(|(k, l)| seg(k, l)).collect();
    SetRow { key: key.into(), title: title.into(), desc: desc.into(), kind: 1, on: false, value: value.into(), opts: ModelRc::new(VecModel::from(o)) }
}

fn step(key: &str, title: &str, desc: &str, value: String) -> SetRow {
    SetRow { key: key.into(), title: title.into(), desc: desc.into(), kind: 2, on: false, value: value.into(), opts: ModelRc::default() }
}

fn info(title: &str, desc: &str) -> SetRow {
    SetRow { key: "".into(), title: title.into(), desc: desc.into(), kind: 3, on: false, value: "".into(), opts: ModelRc::default() }
}

fn button(key: &str, title: &str, desc: &str, label: &str) -> SetRow {
    SetRow { key: key.into(), title: title.into(), desc: desc.into(), kind: 4, on: false, value: label.into(), opts: ModelRc::default() }
}

fn group(title: &str, rows: Vec<SetRow>) -> SetGroup {
    let h = rows.len() as f32 * 68.0 + if title.is_empty() { 0.0 } else { 30.0 };
    SetGroup { title: title.into(), rows: ModelRc::new(VecModel::from(rows)), y: 0.0, h }
}

pub fn tabs() -> Vec<SegItem> {
    vec![seg("general", "Genel"), seg("accounts", "Hesaplar"), seg("game", "Oyun"), seg("perf", "Performans"), seg("about", "Hakkında")]
}

pub fn build(tab: &str, s: &Settings) -> Vec<SetGroup> {
    let a = &s.accessibility;
    match tab {
        "game" => vec![
            group("Varsayılanlar", vec![
                toggle("fullscreen", "Tam ekran başlat", "Oyun doğrudan tam ekran açılır (F11 ile değiştirilebilir).", s.game.fullscreen),
                toggle("companion", "West Companion", "Oyun içi West menüsü (Sağ Shift), düzenlenebilir HUD ve FullBright. Fabric 26.2 ve 1.21.11.", s.companion_enabled),
            ]),
            group("Dünya yedekleri", vec![
                toggle("backup", "Dünyaları yedekle", "Oyundan çıkınca dünyaların otomatik yedeklenir.", s.backup_on_exit),
                toggle("cloud_backup", "Buluta otomatik yedekle", "Oyundan çıkınca paket ve değişen dünyalar West hesabına da yedeklenir. West hesabına giriş gerekir.", s.cloud_backup_auto),
                step("backup_keep", "Saklanacak yedek", "Her dünya için en son bu kadar yedek tutulur; eskiler silinir.", s.backup_keep.to_string()),
            ]),
            group("Java ve bellek", vec![
                toggle("auto_java", "Java'yı otomatik kur", "Her Minecraft sürümüne gereken Java kendiliğinden indirilir. Açık bırakman önerilir.", s.auto_java),
                step("memory", "Varsayılan bellek", "Instance'ın kendi ayarı yoksa kullanılır. 0 = otomatik.", match s.default_memory_mb { Some(m) => format!("{:.1} GB", m as f64 / 1024.0), None => "Otomatik".into() }),
                step("downloads", "Aynı anda indirme", "İnternetin yavaşsa düşür.", s.max_concurrent_downloads.to_string()),
            ]),
        ],
        "perf" => vec![
            group("Oyun içi", vec![
                toggle("west_menus", "West menüleri", "Oyunda West ana menüsü, duraklatma menüsü ve West görünümlü ekranlar.", a.west_menus),
                toggle("west_hud", "West HUD", "FPS, tuşlar, koordinatlar gibi oyun içi öğeler.", a.west_hud),
                toggle("game_anim", "Menü animasyonları", "Oyun içi menü geçişleri.", a.game_animations),
                toggle("smooth_font", "Pürüzsüz yazı tipi", "Oyunda yumuşatılmış yazı.", a.smooth_font),
                toggle("perf_mode", "Performans modu", "Zayıf bilgisayarlar için sade ana menü ve hafifletmeler.", a.performance_mode),
                toggle("low_gfx", "Hafif grafik", "Parçacık, bulut, gölge ve görüş mesafesini azaltır.", a.low_graphics),
            ]),
            group("Hızlandırma", vec![
                toggle("perf_mods", "Optimizasyon modları", "Oynarken Sodium, Lithium, FerriteCore gibi uyumlu modları kurar.", a.perf_mods),
                toggle("smart_boost", "Akıllı hızlandırma", "Donanıma göre oyun ayarları, JVM bayrakları ve işlem önceliği (modsuz).", a.smart_boost),
                toggle("fast_start", "Hızlı açılış", "Oyun ~2 sn önce açılır, ama oyun içi FPS belirgin düşer.", a.fast_start),
            ]),
        ],
        "about" => vec![
            group("West Client (Rust sürümü)", vec![
                info(concat!("Sürüm ", env!("CARGO_PKG_VERSION")), "Slint ile Rust'ta baştan yazıldı. Veriler klasik sürümle ortak."),
                button("check_update", "Güncellemeleri denetle", "Yeni sürüm var mı bakar; sonuç sağ alttaki durum kutusunda görünür.", "Denetle"),
                toggle("auto_update", "Otomatik indir", "Yeni sürümü arka planda indirir; kurmadan önce yine sorar.", s.auto_update),
            ]),
            group("Launcher sürümü", vec![button("switch_classic", "Klasik sürüme geç", "Eski (Tauri) West Client'ı açar. Paketlerin, hesapların ve ayarların aynı kalır.", "Klasik sürüme geç")]),
            group("Veri", vec![info("Veri klasörü", &west_core::paths::Paths::default_root().display().to_string())]),
        ],
        _ => vec![
            group("Genel", vec![
                choice("language", "Dil", "Arayüz dili.", &s.language, &[("tr", "Türkçe"), ("en", "English"), ("de", "Deutsch")]),
                choice("start_page", "Açılış sayfası", "West Client açılınca ilk gösterilen sayfa.", &s.start_page, &[("/", "Ana sayfa"), ("/library", "Kütüphane"), ("/browse", "Keşfet")]),
                toggle("notifications", "Masaüstü bildirimleri", "İndirme bitince, oyun çökünce ya da paketin yeni sürümü çıkınca haber ver.", s.notifications),
                choice("launch_behavior", "Oyun açılınca launcher", "Gizle seçilirse oyun kapanınca West Client geri gelir.", &s.launch_behavior, &[("keep", "Açık kalsın"), ("minimize", "Küçült"), ("hide", "Gizle")]),
            ]),
            group("Oyuncu", vec![
                toggle("discord", "Discord'da göster", "Arkadaşların ne oynadığını Discord profilinde görür.", s.discord_rpc),
                toggle("discord_join", "\"Birlikte oyna\" düğmesi", "Discord profilinde, arkadaşının aynı paketi kurup aynı sunucuya katılacağı bir düğme çıkar.", s.discord_join),
                toggle("music", "Arka plan müziği", "West'e özel sakin bir müzik; launcher ve oyun menülerinde çalar.", s.music),
                toggle("music_in_game", "Oyun içinde de çal", "Dünyadayken Minecraft'ın müziğinin yerine West müziği çalar.", s.music_in_game),
            ]),
        ],
    }
}

/// Bir değişikliği Settings'e uygular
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
        "language" => if let Some(v) = val { s.language = v.into() },
        "start_page" => if let Some(v) = val { s.start_page = v.into() },
        "launch_behavior" => if let Some(v) = val { s.launch_behavior = v.into() },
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

pub fn push(app: &App, s: &Settings) {
    let tab = app.get_set_tab().to_string();
    app.set_set_tabs(ModelRc::new(VecModel::from(tabs())));
    let mut y = 0.0;
    let groups: Vec<SetGroup> = build(&tab, s)
        .into_iter()
        .map(|mut g| {
            g.y = y;
            y += g.h + 24.0;
            g
        })
        .collect();
    app.set_set_groups(ModelRc::new(VecModel::from(groups)));
}

pub fn wire(app: &App, svc: Option<Services>) {
    let cur = {
        let svc = svc.clone();
        move || svc.as_ref().map(|h| h.settings()).unwrap_or_default()
    };
    crate::i18n::apply_lang(&cur().language);
    apply_theme(app, &cur());
    push(app, &cur());
    {
        let (weak, svc_m) = (app.as_weak(), svc.clone());
        let mutate = move |key: String, val: Option<String>, d: i32| {
            let Some(a) = weak.upgrade() else { return };
            let mut s = svc_m.as_ref().map(|h| h.settings()).unwrap_or_default();
            apply(&mut s, &key, val.as_deref(), d);
            if let Some(h) = &svc_m {
                h.save_settings(s.clone());
            }
            if key == "language" {
                crate::i18n::apply_lang(&s.language);
                crate::refresh_all(&a);
            }
            push(&a, &s);
        };
        let m = mutate.clone();
        app.on_set_toggle(move |k| m(k.to_string(), None, 0));
        let m = mutate.clone();
        app.on_set_choose(move |k, v| m(k.to_string(), Some(v.to_string()), 0));
        let m = mutate;
        app.on_set_step(move |k, d| m(k.to_string(), None, d));
        let (weak, svc) = (app.as_weak(), svc.clone());
        app.on_set_tab_changed(move || {
            if let Some(a) = weak.upgrade() {
                push(&a, &svc.as_ref().map(|h| h.settings()).unwrap_or_default());
            }
        });
    }
    {
        let (weak, svc) = (app.as_weak(), svc);
        app.on_check_update(move || {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                a.set_status("Denetleniyor…".into());
                h.check_update(a.as_weak());
            }
        });
    }
    app.on_switch_classic(|| {
        // Yan yana kurulu klasik (Tauri) launcher'ı aç, bunu kapat
        let me = std::env::current_exe().unwrap_or_default();
        let name = if cfg!(windows) { "west-launcher.exe" } else { "west-launcher" };
        let other = me.with_file_name(name);
        if other.exists() && std::process::Command::new(other).spawn().is_ok() {
            let _ = slint::quit_event_loop();
        } else {
            eprintln!("klasik sürüm bu uygulamanın yanında kurulu değil");
        }
    });
}

pub fn demo(_app: &App) {}

/// `WEST_TAB=<sekme>` ile ayar sekmesi önizlemesi
pub fn shot(app: &App, tab: &str) {
    app.set_set_tab(tab.into());
    push(app, &Default::default());
}

/// Vurgu rengi, yoğunluk, animasyon azaltma gibi görünüm ayarlarını `Ufuk`'a uygular (Paket J doldurur)
pub fn apply_theme(_app: &App, _s: &Settings) {}
