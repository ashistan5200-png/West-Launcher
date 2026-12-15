#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// P0 ortak API yüzeyi: paketler doldurana kadar kullanılmayan iskelet işlevleri var
#![allow(dead_code)]

use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::{ComponentHandle, Rgb8Pixel};
use std::rc::Rc;

slint::include_modules!();

mod accounts;
mod ashi;
mod browse;
mod data;
mod deeplink;
mod detail;
mod detail_extra;
mod gallery;
mod home;
mod host;
mod i18n;
mod instance_ops;
mod lifecycle;
mod lock;
mod modals;
mod news;
mod news_assets;
mod onboarding;
mod palette;
mod photo;
mod platform;
mod prefs;
mod render3d;
mod servers;
mod settings;
mod single;
mod skin3d;
mod skinedit;
mod skins;
mod svc;
mod trail;
mod ui_util;
mod update;

pub use host::Services;

/// Diskten paketleri yeniden okur (oluşturma/aktarma/geri yükleme sonrası)
pub use data::reload;

/// Dil değişince Rust'ta üretilen modelleri yeniden basar (Ayarlar satırlarını çağıran ayrıca basar)
pub fn refresh_all(app: &App) {
    data::refresh_library(app);
    detail::sync_inst(app);
    servers::push(app);
    news::push(app);
    gallery::push(app);
    skins::push(app);
    accounts::push(app);
    browse::retranslate(app);
    home::refresh_lang(app);
}

/// Her modülün olay bağlantılarını kurar; sıra sabittir
fn setup(app: &App, host: Option<Services>) {
    ui_util::wire(app);
    data::wire(app, host.clone());
    news::wire(app, host.clone());
    gallery::wire(app, host.clone());
    browse::wire(app, host.clone());
    detail::wire(app, host.clone());
    accounts::wire(app, host.clone());
    modals::wire(app, host.clone());
    settings::wire(app, host.clone());
    skins::wire(app, host.clone());
    servers::wire(app, host.clone());
    home::wire(app, host.clone());
    deeplink::wire(app, host.clone());
    update::wire(app, host.clone());
    instance_ops::wire(app, host.clone());
    onboarding::wire(app, host.clone());
    palette::wire(app, host.clone());
    lock::wire(app, host.clone());
    ashi::wire(app, host.clone());
    photo::wire(app, host.clone());
    skinedit::wire(app, host.clone());
    skin3d::wire(app);
    app.on_open_url(|u| platform::open_url(&u));
    let weak = app.as_weak();
    app.global::<MainState>().on_refocus(move || {
        if let Some(a) = weak.upgrade() {
            a.invoke_refocus();
        }
    });
    if host.is_none() {
        demo(app);
    }
}

/// Başsız önizleme: ağ ve disk olmadan örnek verilerle her ekran çizilebilsin
fn demo(app: &App) {
    servers::demo(app);
    news::demo(app);
    accounts::demo(app);
    detail::demo(app);
    home::demo(app);
    browse::demo(app);
    gallery::demo(app);
    skins::demo(app);
    modals::demo(app);
    settings::demo(app);
    deeplink::demo(app);
    update::demo(app);
    instance_ops::demo(app);
    onboarding::demo(app);
    palette::demo(app);
    ashi::demo(app);
    photo::demo(app);
    skinedit::demo(app);
    skin3d::demo(app);
}

/// `WEST_OVERLAY=<ad>`: ilgili katmanı örnek verisiyle açar
fn overlay_shot(app: &App, name: &str) {
    match name {
        "invite" => deeplink::shot(app, name),
        "update" => update::shot(app, name),
        "lightbox" => gallery::shot(app, name),
        "photo" => photo::shot(app, name),
        "skinedit" => skinedit::shot(app, name),
        n if n.starts_with("ashi") || n.starts_with("solver") => ashi::shot(app, name),
        "wizard" | "tour" => onboarding::shot(app, name),
        "palette" => palette::shot(app, name),
        "project" | "picker" => browse::shot(app, name),
        "libmenu" | "rename" | "pickver" => instance_ops::shot(app, name),
        "homeedit" => home::shot(app, name),
        "newsassets" => news::shot(app, name),
        "confirm" => ui_util::confirm(app, &i18n::tr("Instance silinsin mi?"), &i18n::tr("Çöp Kutusu'na taşınır, 30 gün içinde geri yükleyebilirsin."), &i18n::tr("Sil"), true, |_| {}),
        "playlink" => ui_util::confirm(app, &i18n::tr("Bir bağlantı oyunu başlatmak istiyor"), &i18n::trf("{0} oyununu {1} sunucusunda başlat?", &[&"Mavi Vadi Survival", &"play.ornek.net"]), &i18n::tr("Başlat"), false, |_| {}),
        "lock" | "lock-error" | "lock-forgot" => lock::shot(app, name),
        "toast" => {
            ui_util::toast(app, "ok", &i18n::tr("Bağlantı panoya kopyalandı"));
            ui_util::toast(app, "error", &i18n::tr("İndirme başarısız oldu"));
            ui_util::toast(app, "info", &i18n::tr("Yeni ekran görüntüsü"));
        }
        other => eprintln!("bilinmeyen WEST_OVERLAY: {other}"),
    }
}

struct Headless(Rc<MinimalSoftwareWindow>);
impl slint::platform::Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn slint::platform::WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// `--shot dosya.png [genişlik yükseklik]`: ekran olmadan yazılım çizimiyle ekran görüntüsü al
fn screenshot(path: &str, w: u32, h: u32, page: i32) {
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(win.clone()))).unwrap();
    let app = App::new().unwrap();
    setup(&app, None);
    if let Ok(l) = std::env::var("WEST_LANG") {
        i18n::apply_lang(&l);
        refresh_all(&app);
    }
    app.set_page(page);
    if let Ok(t) = std::env::var("WEST_TAB") {
        settings::shot(&app, &t);
    }
    if let Ok(m) = std::env::var("WEST_MODAL") {
        modals::shot(&app, m.parse().unwrap_or(0));
    }
    if let Ok(t) = std::env::var("WEST_DET_TAB") {
        detail::shot(&app, &t);
    }
    if let Ok(o) = std::env::var("WEST_OVERLAY") {
        overlay_shot(&app, &o);
    }
    let anim = std::env::var("WEST_ANIM").ok();
    let t = std::env::var("WEST_T").ok().and_then(|v| v.parse::<f32>().ok());
    if anim.is_some() || t.is_some() {
        skin3d::shot(&app, anim.as_deref().unwrap_or("idle"), t.unwrap_or(0.0));
    }
    app.show().unwrap();
    win.set_size(slint::PhysicalSize::new(w, h));
    let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
    win.draw_if_needed(|r| {
        r.render(&mut buf, w as usize);
    });
    if let Ok(sim) = std::env::var("WEST_SIM") {
        use slint::platform::{PointerEventButton, WindowEvent};
        use slint::LogicalPosition as P;
        let ev = |e: WindowEvent| win.dispatch_event(e);
        for step in sim.split(';') {
            let v: Vec<&str> = step.split(',').collect();
            let (x, y) = (v.get(1).and_then(|s| s.parse().ok()).unwrap_or(0.0f32), v.get(2).and_then(|s| s.parse().ok()).unwrap_or(0.0f32));
            let position = P::new(x, y);
            match v[0] {
                "d" => ev(WindowEvent::PointerPressed { position, button: PointerEventButton::Left }),
                "r" => ev(WindowEvent::PointerPressed { position, button: PointerEventButton::Right }),
                "m" => ev(WindowEvent::PointerMoved { position }),
                "u" => ev(WindowEvent::PointerReleased { position, button: PointerEventButton::Left }),
                "ur" => ev(WindowEvent::PointerReleased { position, button: PointerEventButton::Right }),
                _ => {}
            }
            slint::platform::update_timers_and_animations();
            win.draw_if_needed(|r| { r.render(&mut buf, w as usize); });
        }
    }
    let raw: Vec<u8> = buf.iter().flat_map(|p| [p.r, p.g, p.b]).collect();
    image::save_buffer(path, &raw, w, h, image::ColorType::Rgb8).unwrap();
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--shot") {
        let path = args.get(i + 1).cloned().unwrap_or_else(|| "shot.png".into());
        let w = args.get(i + 2).and_then(|v| v.parse().ok()).unwrap_or(1600);
        let h = args.get(i + 3).and_then(|v| v.parse().ok()).unwrap_or(1000);
        let page = args.iter().position(|a| a == "--page").and_then(|j| args.get(j + 1)).and_then(|v| v.parse().ok()).unwrap_or(0);
        screenshot(&path, w, h, page);
        return;
    }
    let launch = lifecycle::LaunchArgs {
        minimized: args.iter().any(|a| a == "--minimized"),
        urls: args.iter().filter(|a| a.starts_with("westclient://")).cloned().collect(),
    };
    // Önce tek örnek talep edilir: iletilen ikinci süreç günlük dosyasını kesmesin
    if let single::Claim::Forwarded = single::claim_or_forward(&launch.urls) {
        return;
    }
    lifecycle::init_logging();
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("tokio başlatılamadı");
    west_core::host::set_runtime(rt.handle().clone());
    let app = App::new().unwrap();
    let services = Services::start(app.as_weak(), rt.handle().clone());
    setup(&app, Some(services.clone()));
    lifecycle::startup(&services, &launch);
    // Pencerenin X'i uygulamayı kapatır; oyun çalışırken pencere `hide` ile gizlenir (kapatma isteği değildir)
    // ve olay döngüsü `run_event_loop_until_quit` sayesinde yaşamaya devam eder.
    app.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    // Sınama kancası: WEST_TEST_CLOSE_MS sonra pencere kapatma isteği simüle edilir
    if let Some(ms) = std::env::var("WEST_TEST_CLOSE_MS").ok().and_then(|v| v.parse::<u64>().ok()) {
        let weak = app.as_weak();
        slint::Timer::single_shot(std::time::Duration::from_millis(ms), move || {
            if let Some(a) = weak.upgrade() {
                a.window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
            }
        });
    }
    app.show().unwrap();
    slint::run_event_loop_until_quit().unwrap();
    single::shutdown();
    prefs::flush();
    std::process::exit(0);
}
