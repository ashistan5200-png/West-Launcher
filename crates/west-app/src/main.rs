use slint::Model as _;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::{ModelRc, Rgb8Pixel, SharedString, VecModel};
use std::rc::Rc;
use west_core::instance::InstanceManager;
use west_core::paths::Paths;

slint::include_modules!();

mod data;
mod detail;
mod host;
mod news;
mod gallery;
mod home;
mod accounts;
mod browse;
mod modals;
mod servers;
mod settings;
mod skins;

thread_local! {
    static ALL: std::cell::RefCell<Vec<data::Entry>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn refresh_library(app: &App) {
    ALL.with(|all| {
        let lib = data::library(&all.borrow(), &host::running_ids(), app.get_lib_query().as_str(), app.get_lib_filter().as_str(), app.get_lib_sort());
        app.set_lib_items(ModelRc::new(VecModel::from(lib.items)));
        app.set_lib_filters(ModelRc::new(VecModel::from(lib.filters)));
        app.set_lib_eyebrow(lib.eyebrow.into());
    });
}

/// Diskten paketleri yeniden okur (oluşturma/aktarma/geri yükleme sonrası)
pub fn reload(app: &App) {
    let paths = Paths::new(Paths::default_root());
    let entries = data::from_instances(&InstanceManager::new(&paths).list().unwrap_or_default());
    ALL.with(|a| *a.borrow_mut() = entries.clone());
    let home = data::library(&entries, &host::running_ids(), "", "all", 0);
    app.set_instances(ModelRc::new(VecModel::from(home.items)));
    refresh_library(app);
}

fn setup(app: &App, host: Option<host::Services>) {
    let paths = Paths::new(Paths::default_root());
    let mut entries = data::from_instances(&InstanceManager::new(&paths).list().unwrap_or_default());
    if entries.is_empty() && host.is_none() {
        entries = data::demo();
    }
    ALL.with(|a| *a.borrow_mut() = entries.clone());
    // Ana sayfa: en son oynanan
    let home = data::library(&entries, &host::running_ids(), "", "all", 0);
    app.set_instances(ModelRc::new(VecModel::from(home.items)));
    refresh_library(app);
    let weak = app.as_weak();
    app.on_lib_changed(move || {
        if let Some(a) = weak.upgrade() {
            refresh_library(&a);
        }
    });
    let weak = app.as_weak();
    app.on_srv_changed(move || {
        if let Some(a) = weak.upgrade() {
            servers::push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_news_changed(move || {
        if let Some(a) = weak.upgrade() {
            news::push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_gal_changed(move || {
        if let Some(a) = weak.upgrade() {
            gallery::push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_gal_refresh(move || gallery::refresh(weak.clone()));
    app.on_gal_open_folder(gallery::open_folder);
    if host.is_some() {
        gallery::refresh(app.as_weak());
    }
    app.set_br_kinds(ModelRc::new(VecModel::from(browse::kinds())));
    app.set_br_loaders(ModelRc::new(VecModel::from(browse::loaders())));
    app.set_br_sorts(ModelRc::new(VecModel::from(browse::sorts())));
    if let Some(h) = host.clone() {
        let weak = app.as_weak();
        app.on_br_search(move || {
            if let Some(a) = weak.upgrade() {
                h.browse(browse::query(&a));
            }
        });
        h2_initial_search(&host, app);
    }
    let weak = app.as_weak();
    app.on_open_instance(move |id| detail::open(weak.clone(), id.to_string()));
    let weak = app.as_weak();
    app.on_det_toggle(move |k| {
        if let Some(a) = weak.upgrade() {
            detail::toggle(&a, &k);
        }
    });
    let weak = app.as_weak();
    app.on_det_open_folder(move || {
        if let Some(a) = weak.upgrade() {
            detail::open_folder(&a.get_det_id());
        }
    });
    accounts::push(app);
    {
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_acc_add(move |n| {
            let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) else { return };
            match h.add_offline(n.to_string()) {
                Ok(()) => a.set_acc_msg("".into()),
                Err(e) => a.set_acc_msg(e.into()),
            }
            accounts::push(&a);
        });
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_acc_select(move |u| {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                h.set_active(u.to_string());
                accounts::push(&a);
            }
        });
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_acc_remove(move |u| {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                h.remove_account(u.to_string());
                accounts::push(&a);
            }
        });
        let svc = host.clone();
        app.on_acc_ms(move || {
            if let Some(h) = &svc {
                h.ms_login();
            }
        });
    }
    modals::wire(app, host.clone());
    {
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_check_update(move || {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                a.set_status("Denetleniyor…".into());
                h.check_update(a.as_weak());
            }
        });
    }
    app.on_open_url(|u| open_url(&u));
    let svc = host.clone();
    let cur = move || svc.as_ref().map(|h| h.settings()).unwrap_or_default();
    settings::push(app, &cur());
    {
        let (weak, svc) = (app.as_weak(), host.clone());
        let mutate = move |key: String, val: Option<String>, d: i32| {
            let Some(a) = weak.upgrade() else { return };
            let mut s = svc.as_ref().map(|h| h.settings()).unwrap_or_default();
            settings::apply(&mut s, &key, val.as_deref(), d);
            if let Some(h) = &svc {
                h.save_settings(s.clone());
            }
            settings::push(&a, &s);
        };
        let m = mutate.clone();
        app.on_set_toggle(move |k| m(k.to_string(), None, 0));
        let m = mutate.clone();
        app.on_set_choose(move |k, v| m(k.to_string(), Some(v.to_string()), 0));
        let m = mutate;
        app.on_set_step(move |k, d| m(k.to_string(), None, d));
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_set_tab_changed(move || {
            if let Some(a) = weak.upgrade() {
                settings::push(&a, &svc.as_ref().map(|h| h.settings()).unwrap_or_default());
            }
        });
    }
    let weak = app.as_weak();
    {
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_skin_upload(move || {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                if let Some(f) = rfd::FileDialog::new().add_filter("Skin (PNG)", &["png"]).pick_file() {
                    h.import_skin(a.as_weak(), f.display().to_string());
                }
            }
        });
        if let Some(h) = &host {
            h.load_skins(app.as_weak());
        }
    }
    {
        let (weak, svc) = (app.as_weak(), host.clone());
        app.on_skin_apply(move || {
            if let (Some(a), Some(h)) = (weak.upgrade(), svc.as_ref()) {
                a.set_skin_apply_msg("Uygulanıyor…".into());
                h.apply_skin(a.as_weak(), a.get_skin_selected().to_string());
            }
        });
    }
    app.on_skin_changed(move || {
        if let Some(a) = weak.upgrade() {
            skins::push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_skin_select(move |id| {
        if let Some(a) = weak.upgrade() {
            a.set_skin_selected(id);
            skins::push(&a);
        }
    });
    let svc_fav = host.clone();
    let svc_slim = host.clone();
    let svc_del = host.clone();
    let weak = app.as_weak();
    app.on_skin_toggle_fav(move || {
        if let Some(a) = weak.upgrade() {
            let id = a.get_skin_selected().to_string();
            if let Some(s) = skins::SKINS.lock().unwrap().iter_mut().find(|s| s.id == id) {
                s.favorite = !s.favorite;
                if let Some(h) = &svc_fav {
                    h.update_skin(s.id.clone(), None, Some(s.favorite));
                }
            }
            skins::push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_skin_set_slim(move |v| {
        if let Some(a) = weak.upgrade() {
            let id = a.get_skin_selected().to_string();
            if let Some(s) = skins::SKINS.lock().unwrap().iter_mut().find(|s| s.id == id) {
                s.slim = v;
                if let Some(h) = &svc_slim {
                    h.update_skin(s.id.clone(), Some(v), None);
                }
            }
            skins::push(&a);
        }
    });
    let weak = app.as_weak();
    app.on_skin_delete(move || {
        if let Some(a) = weak.upgrade() {
            let id = a.get_skin_selected().to_string();
            if let Some(h) = &svc_del {
                h.delete_skin(id.clone());
            }
            skins::SKINS.lock().unwrap().retain(|s| s.id != id);
            a.set_skin_selected("".into());
            skins::push(&a);
        }
    });
    app.on_srv_copy(|addr| {
        let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(addr.to_string()));
    });
    {
        let svc = host.clone();
        app.on_srv_join(move |addr| {
            if let Some(h) = &svc {
                h.join_server(addr.to_string());
            }
        });
    }
    let (g, e) = home::greeting();
    app.set_greeting(SharedString::from(g));
    app.set_home_eyebrow(SharedString::from(e));
    if host.is_some() {
        home::load(app.as_weak());
    }
    match host {
        Some(h) => {
            h.load_remote();
            let h3 = h.clone();
            app.on_srv_refresh(move || h3.spawn_servers());
            let h2 = h.clone();
            app.on_play(move |id| h2.play(id.to_string()));
        }
        None => {
            app.on_play(|id| println!("oyna: {id}"));
            app.on_srv_refresh(|| {});
            // Önizleme: örnek sunucular
            *servers::ROWS.lock().unwrap() = servers::demo();
            servers::push(app);
            *news::NOTES.lock().unwrap() = news::demo();
            news::push(app);
            accounts::demo(app);
            detail::demo(app);
            if let Some(i) = app.get_instances().iter().next() {
                app.set_det_inst(i);
            }
            home::demo(app);
            browse::demo(app);
            *gallery::SHOTS.lock().unwrap() = gallery::demo();
            gallery::push(app);
            *skins::SKINS.lock().unwrap() = skins::demo();
            skins::push(app);
        }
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
    app.set_page(page);
    if let Ok(t) = std::env::var("WEST_TAB") {
        app.set_set_tab(t.into());
        settings::push(&app, &Default::default());
    }
    if let Ok(m) = std::env::var("WEST_MODAL") {
        let m: i32 = m.parse().unwrap_or(0);
        app.set_modal(m);
        app.set_new_version("26.2".into());
        if m >= 2 {
            let r = |t: &str, k: &str| ListRow { title: t.into(), sub: "Fabric 1.21.4 · 12 gün kaldı".into(), key: k.into(), color: data::hsl(200.0, 0.5, 0.42), extra: t.chars().next().unwrap().to_string().into() };
            modals::set_rows(&app, vec![r("Eski Survival", "a"), r("Test Paketi", "b")]);
        }
    }
    app.show().unwrap();
    win.set_size(slint::PhysicalSize::new(w, h));
    let mut buf = vec![Rgb8Pixel::default(); (w * h) as usize];
    win.draw_if_needed(|r| {
        r.render(&mut buf, w as usize);
    });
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
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("tokio başlatılamadı");
    west_core::host::set_runtime(rt.handle().clone());
    let app = App::new().unwrap();
    let services = host::Services::start(app.as_weak(), rt.handle().clone());
    setup(&app, Some(services));
    app.show().unwrap();
    slint::run_event_loop_until_quit().unwrap();
}

fn h2_initial_search(host: &Option<host::Services>, app: &App) {
    if let Some(h) = host {
        h.browse(browse::query(app));
    }
}

fn open_url(u: &str) {
    if !u.starts_with("https://") {
        return;
    }
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("rundll32").args(["url.dll,FileProtocolHandler", u]).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(u).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(u).spawn();
}
