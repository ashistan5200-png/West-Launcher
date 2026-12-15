//! Kurulum sihirbazı ve tanıtım turu (SetupWizard.tsx ve AshiTour.tsx portu).
//!
//! - Sihirbaz: hoş geldin (dil) → giriş (Microsoft cihaz kodu / offline ad) → aktarım (diğer launcher'lar) → hazır.
//!   Açılışta `onboarding_done` yoksa ve hesap da yoksa kendiliğinden açılır.
//! - Tur: kenar çubuğundaki öğeleri çerçeveler ve Ashi anlatır. Hedef geometrisi `ui/overlays/tour.slint` içindedir.
//! - Arayüz: `ui/overlays/{wizard,tour}.slint`; iş katmanı: `svc/onboarding.rs`.

use crate::i18n::{tr, trf};
use crate::{App, Services, TourState, WizRow, WizardState};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::time::Duration;
use west_core::importer::Found;

#[derive(Default)]
struct Wiz {
    found: Vec<Found>,
    checked: Vec<bool>,
    scanned: bool,
}

thread_local! {
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
    static WIZ: RefCell<Wiz> = RefCell::new(Wiz::default());
    static POLL: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

fn svc() -> Option<Services> {
    SVC.with(|s| s.borrow().clone())
}

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc.clone());
    wire_wizard(app);
    wire_tour(app);
    // Açılışta: ilk kurulum ise sihirbaz; hesabı olan eski kullanıcıya gösterilmez
    if let Some(s) = svc {
        let settings = s.settings();
        if !settings.onboarding_done {
            let n = west_core::accounts::AccountStore::load(&west_core::paths::Paths::new(west_core::paths::Paths::default_root()).accounts_file()).views().len();
            if n == 0 {
                start_wizard(app);
            } else {
                s.onboarding_done();
            }
        }
    }
}

pub fn demo(_app: &App) {}

/// `WEST_OVERLAY=wizard|tour`; `WEST_T` = adım (wizard: 0..3, 1.5 = Microsoft kodu gösterilir)
pub fn shot(app: &App, overlay: &str) {
    let t = std::env::var("WEST_T").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.0);
    if overlay == "tour" {
        start_tour(app);
        set_tour_step(app, t as usize);
        return;
    }
    let st = app.global::<WizardState>();
    start_wizard(app);
    st.set_step((t as i32).clamp(0, 3));
    if t.fract() > 0.0 && t as i32 == 1 {
        st.set_code("WXYZ-4821".into());
        st.set_url("https://microsoft.com/link".into());
    }
    if t as i32 == 2 {
        let demo = vec![
            ("Hayatta Kalma 1.21", "Modrinth App · 1.21.4 · 42 mod · 3 dünya", true),
            ("Sodium Denemesi", "Prism Launcher · 1.20.1 · 18 mod · 1 dünya", true),
            ("Eski Sunucu", "CurseForge · 1.19.2 · 7 mod · 0 dünya", false),
        ];
        let rows: Vec<WizRow> = demo.iter().map(|(a, b, c)| WizRow { title: (*a).into(), sub: (*b).into(), checked: *c }).collect();
        st.set_found(ModelRc::new(VecModel::from(rows)));
        st.set_scanning(false);
        st.set_found_text(trf("Bilgisayarında {0} buldum ({1} instance). Modlarını, ayarlarını ve paketlerini West Client'a taşıyabilirim; orijinallerine dokunmam.", &[&"Modrinth App, Prism Launcher, CurseForge", &3]).into());
    }
    if t as i32 == 3 || t as i32 == 1 {
        st.set_has_account(t as i32 == 3);
        st.set_account_names("WestOyuncu".into());
    }
}

// ───────────────────────── sihirbaz ─────────────────────────

/// Kurulum sihirbazını baştan açar
pub fn start_wizard(app: &App) {
    let st = app.global::<WizardState>();
    st.set_step(0);
    st.set_lang(west_core::i18n::lang().into());
    st.set_name("".into());
    st.set_error("".into());
    st.set_busy(false);
    st.set_ms_busy(false);
    st.set_code("".into());
    st.set_url("".into());
    st.set_import_msg("".into());
    st.set_tour(true);
    st.set_scanning(false);
    st.set_found(ModelRc::new(VecModel::from(Vec::<WizRow>::new())));
    WIZ.with(|w| *w.borrow_mut() = Wiz::default());
    app.set_acc_code("".into());
    refresh_account(app);
    st.set_open(true);
    crate::ashi::set_mood(app, "sit-wave");
}

fn refresh_account(app: &App) {
    let names: Vec<String> = app.get_acc_items().iter().map(|a| a.name.to_string()).collect();
    let st = app.global::<WizardState>();
    st.set_has_account(!names.is_empty());
    st.set_account_names(names.join(", ").into());
}

/// Giriş adımındayken Microsoft girişinin ilerlemesini izler
fn start_poll(app: &App) {
    let weak = app.as_weak();
    let t = Timer::default();
    t.start(TimerMode::Repeated, Duration::from_millis(900), move || {
        let Some(a) = weak.upgrade() else { return };
        let st = a.global::<WizardState>();
        if !st.get_open() {
            POLL.with(|p| *p.borrow_mut() = None);
            return;
        }
        if st.get_step() != 1 {
            return;
        }
        let before = st.get_has_account();
        crate::accounts::push(&a);
        refresh_account(&a);
        if st.get_has_account() && !before {
            st.set_code("".into());
            st.set_ms_busy(false);
            st.set_error("".into());
            crate::ashi::set_mood(&a, "happy");
        } else if !st.get_has_account() {
            let code = a.get_acc_code();
            if !code.is_empty() {
                st.set_code(code);
                st.set_url(a.get_acc_url());
                st.set_ms_busy(false);
            } else if st.get_ms_busy() && !a.get_acc_msg().is_empty() {
                st.set_error(a.get_acc_msg());
                st.set_ms_busy(false);
            }
        }
    });
    POLL.with(|p| *p.borrow_mut() = Some(t));
}

fn wire_wizard(app: &App) {
    let st = app.global::<WizardState>();
    let weak = app.as_weak();
    st.on_set_lang(move |l| {
        let Some(a) = weak.upgrade() else { return };
        crate::i18n::apply_lang(&l);
        if let Some(s) = svc() {
            s.set_language(&l);
        }
        crate::refresh_all(&a);
        a.global::<WizardState>().set_lang(l);
    });
    let weak = app.as_weak();
    st.on_ms_login(move || {
        let Some(a) = weak.upgrade() else { return };
        let st = a.global::<WizardState>();
        a.set_acc_code("".into());
        a.set_acc_msg("".into());
        st.set_error("".into());
        match svc() {
            Some(s) => {
                st.set_ms_busy(true);
                s.ms_login();
                start_poll(&a);
            }
            None => st.set_error(tr("Bu önizlemede giriş yapılamaz.").into()),
        }
    });
    let weak = app.as_weak();
    st.on_open_url(move || {
        if let Some(a) = weak.upgrade() {
            let u = a.global::<WizardState>().get_url();
            if !u.is_empty() {
                crate::platform::open_url(&u);
            }
        }
    });
    let weak = app.as_weak();
    st.on_toggle_found(move |i| {
        let Some(a) = weak.upgrade() else { return };
        let st = a.global::<WizardState>();
        let mut rows: Vec<WizRow> = st.get_found().iter().collect();
        if let Some(r) = rows.get_mut(i as usize) {
            r.checked = !r.checked;
        }
        WIZ.with(|w| {
            if let Some(c) = w.borrow_mut().checked.get_mut(i as usize) {
                *c = !*c;
            }
        });
        st.set_found(ModelRc::new(VecModel::from(rows)));
    });
    let weak = app.as_weak();
    st.on_next(move || {
        if let Some(a) = weak.upgrade() {
            next(&a);
        }
    });
    let weak = app.as_weak();
    st.on_skip(move || {
        if let Some(a) = weak.upgrade() {
            go(&a, 2);
        }
    });
    let weak = app.as_weak();
    st.on_back(move || {
        if let Some(a) = weak.upgrade() {
            let st = a.global::<WizardState>();
            go(&a, (st.get_step() - 1).max(0));
        }
    });
    let weak = app.as_weak();
    st.on_finish(move || {
        if let Some(a) = weak.upgrade() {
            finish(&a);
        }
    });
}

fn go(app: &App, to: i32) {
    let st = app.global::<WizardState>();
    st.set_error("".into());
    st.set_step(to);
    crate::ashi::set_mood(app, if to == 3 { "sit-wave" } else { "sit" });
    if to == 1 && !st.get_has_account() {
        start_poll(app);
    }
    if to == 2 {
        let first = WIZ.with(|w| !std::mem::replace(&mut w.borrow_mut().scanned, true));
        if first {
            match svc() {
                Some(s) => {
                    st.set_scanning(true);
                    s.wizard_detect();
                }
                None => st.set_scanning(false),
            }
        }
    }
}

fn next(app: &App) {
    let st = app.global::<WizardState>();
    let step = st.get_step();
    if step == 1 && !st.get_has_account() {
        let name = st.get_name().trim().to_string();
        if name.is_empty() {
            st.set_error(tr("Bir kullanıcı adı yaz ya da \"Şimdilik atla\" de.").into());
            return;
        }
        if name.chars().count() < 3 {
            st.set_error(tr("Kullanıcı adı en az 3 karakter olmalı.").into());
            return;
        }
        if let Some(s) = svc() {
            if let Err(e) = s.add_offline(name) {
                st.set_error(e.into());
                return;
            }
            crate::accounts::push(app);
            refresh_account(app);
        }
    }
    if step == 1 {
        let pw = st.get_password().to_string();
        if !pw.is_empty() {
            if pw.chars().count() < 4 {
                st.set_error(tr("En az 4 karakter").into());
                return;
            }
            if let Some(s) = svc() {
                match s.set_launcher_password(Some(pw)) {
                    Ok(_) => {
                        st.set_password("".into());
                        crate::settings::lock_changed(true);
                    }
                    Err(e) => {
                        st.set_error(e.into());
                        return;
                    }
                }
            }
        }
    }
    go(app, (step + 1).min(3));
}

/// Tarama bitti (arayüz iş parçacığı)
pub fn got_found(app: &App, list: Vec<Found>) {
    let st = app.global::<WizardState>();
    let rows: Vec<WizRow> = list
        .iter()
        .map(|f| WizRow {
            title: f.name.clone().into(),
            sub: trf("{0} · {1} · {2} mod · {3} dünya", &[&f.launcher.label(), &f.mc_version.clone().unwrap_or_default(), &f.mod_count, &f.world_count]).into(),
            checked: true,
        })
        .collect();
    let mut names: Vec<&str> = list.iter().map(|f| f.launcher.label()).collect();
    names.dedup();
    let mut uniq: Vec<&str> = Vec::new();
    for n in names {
        if !uniq.contains(&n) {
            uniq.push(n);
        }
    }
    st.set_found_text(trf("Bilgisayarında {0} buldum ({1} instance). Modlarını, ayarlarını ve paketlerini West Client'a taşıyabilirim; orijinallerine dokunmam.", &[&uniq.join(", "), &list.len()]).into());
    WIZ.with(|w| {
        let mut w = w.borrow_mut();
        w.checked = vec![true; list.len()];
        w.found = list;
    });
    st.set_found(ModelRc::new(VecModel::from(rows)));
    st.set_scanning(false);
}

fn finish(app: &App) {
    let st = app.global::<WizardState>();
    let picked: Vec<Found> = WIZ.with(|w| {
        let w = w.borrow();
        w.found.iter().zip(&w.checked).filter(|(_, c)| **c).map(|(f, _)| f.clone()).collect()
    });
    if let Some(s) = svc() {
        s.onboarding_done();
        if !picked.is_empty() {
            crate::ui_util::toast(app, "info", &trf("{0} paket aktarılıyor…", &[&picked.len()]));
            s.wizard_import(picked);
        }
    }
    st.set_open(false);
    POLL.with(|p| *p.borrow_mut() = None);
    crate::ashi::set_mood(app, "happy");
    if st.get_tour() {
        start_tour(app);
    }
}

// ───────────────────────── tur ─────────────────────────

struct Step {
    page: i32,
    /// -1 ekran ortası, 0..7 kenar çubuğu öğesi, 100 içerik alanı
    target: i32,
    title: String,
    text: String,
    /// "Bu ne işe yarıyor?" ile açılan ek açıklama (boşsa bağlantı görünmez)
    more: String,
    mood: &'static str,
}

fn steps() -> Vec<Step> {
    let s = |page, target, title: &str, text: &str, more: &str, mood| Step { page, target, title: tr(title), text: tr(text), more: if more.is_empty() { String::new() } else { tr(more) }, mood };
    // tr-keys-begin 0,1,2
    vec![
        s(0, -1, "Selam, ben Ashi!", "West Client'a hoş geldin. Sana birkaç dakikada her şeyi gezdireyim; istediğin an geçebilirsin.", "Ben bu launcher'ın rehberi ve iz sürücüsüyüm: mod bulurum, çöken paketlerde suçlu modu yakalarım, sorularını cevaplarım.", "wave"),
        s(0, 100, "Ana sayfa", "Son oynadığın paketler, dünyaların ve sunucuların burada. Oyna düğmesiyle tek tıkta oyuna girersin.", "", "idle"),
        s(1, 1, "Kütüphane", "Tüm instance'ların burada. Her biri kendi modları, ayarları ve dünyalarıyla tamamen ayrı.", "Vanilla, Fabric, Quilt, Forge ve NeoForge destekliyorum. Bir instance'ı klonlayabilir ya da şablon yapıp yeni paketlere temel olarak kullanabilirsin.", "idle"),
        s(2, 2, "Keşfet", "Modrinth'teki on binlerce içeriği sürüme, yükleyiciye ve kategoriye göre süzerim. Mod, modpack, shader ve resource pack tek tıkla kurulur.", "Bir modun ihtiyaç duyduğu kütüphaneleri (Fabric API, Architectury…) kendim bulup kurarım; zaten kuruluysa atlarım.", "search"),
        s(4, 4, "Skinler", "Skin arşivin, 3D önizleme ve hesapların burada.", "Bilgisayarından .png yükleyebilir, bir oyuncunun skinini alabilir, favorilerini saklayıp tek tıkla hesabına uygulayabilirsin.", "think"),
        s(5, 5, "Ekran görüntüleri", "Oyunda F2'ye bastığın an fotoğraf burada belirir. Kırp, filtre uygula, üzerine yaz.", "Düzenlemeler her zaman kopya olarak kaydedilir; orijinal dosyan hiç değişmez. Panoya kopyalayıp Discord'a yapıştırabilirsin.", "celebrate"),
        s(7, 7, "Ayarlar", "Dil, görünüm, bellek, Java ve hesaplar burada. Sihirbazı ve bu turu da buradan yeniden açabilirsin.", "", "idle"),
        s(0, -1, "Hızlı arama", "Ctrl+K ile komut paletini aç: paket, sayfa ve ayar ara, hemen git. Hepsi bu kadar; iyi oyunlar!", "", "wave"),
    ]
    // tr-keys-end
}

/// Tanıtım turunu başlatır
pub fn start_tour(app: &App) {
    app.global::<crate::PaletteState>().set_open(false);
    app.global::<WizardState>().set_open(false);
    set_tour_step(app, 0);
    app.global::<TourState>().set_open(true);
}

fn set_tour_step(app: &App, i: usize) {
    let list = steps();
    let i = i.min(list.len() - 1);
    let st = app.global::<TourState>();
    let s = &list[i];
    app.set_page(s.page);
    st.set_count(list.len() as i32);
    st.set_step(i as i32);
    st.set_target(s.target);
    st.set_title(s.title.clone().into());
    st.set_text(s.text.clone().into());
    st.set_more(s.more.clone().into());
    st.set_show_more(false);
    st.set_last(i + 1 == list.len());
    crate::ashi::set_mood(app, s.mood);
    st.set_open(true);
}

fn end_tour(app: &App) {
    app.global::<TourState>().set_open(false);
    crate::prefs::set("tour.done", &true);
    app.set_page(0);
    crate::ashi::set_mood(app, "happy");
    app.global::<crate::MainState>().invoke_refocus();
}

fn wire_tour(app: &App) {
    let st = app.global::<TourState>();
    st.on_toggle_more({
        let weak = app.as_weak();
        move || {
            if let Some(a) = weak.upgrade() {
                let st = a.global::<TourState>();
                st.set_show_more(!st.get_show_more());
            }
        }
    });
    let weak = app.as_weak();
    st.on_next(move || {
        if let Some(a) = weak.upgrade() {
            tour_next(&a);
        }
    });
    let weak = app.as_weak();
    st.on_back(move || {
        if let Some(a) = weak.upgrade() {
            let i = a.global::<TourState>().get_step();
            set_tour_step(&a, (i - 1).max(0) as usize);
        }
    });
    let weak = app.as_weak();
    st.on_skip(move || {
        if let Some(a) = weak.upgrade() {
            end_tour(&a);
        }
    });
}

fn tour_next(app: &App) {
    let st = app.global::<TourState>();
    if st.get_last() {
        end_tour(app);
    } else {
        set_tour_step(app, st.get_step() as usize + 1);
    }
}

/// Tur açıkken tuşlar: Esc geç, sağ/Enter ileri, sol geri
pub fn tour_key(app: &App, text: &str) -> bool {
    let st = app.global::<TourState>();
    match text {
        "\u{1b}" => end_tour(app),
        "\u{f703}" | "\n" | "\r" => tour_next(app),
        "\u{f702}" => set_tour_step(app, (st.get_step() - 1).max(0) as usize),
        _ => return false,
    }
    true
}
