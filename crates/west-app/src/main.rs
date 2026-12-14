use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::{ModelRc, Rgb8Pixel, SharedString, VecModel};
use std::rc::Rc;
use west_core::instance::InstanceManager;
use west_core::paths::Paths;

slint::include_modules!();

fn load_items() -> Vec<InstanceItem> {
    let paths = Paths::new(Paths::default_root());
    let list = InstanceManager::new(&paths).list().unwrap_or_default();
    let mut items: Vec<_> = list
        .iter()
        .map(|i| InstanceItem {
            id: i.id.clone().into(),
            name: i.name.clone().into(),
            detail: format!("Minecraft {} · {:?}", i.mc_version, i.loader.kind).into(),
            played: match i.last_played {
                Some(t) => format!("son oynanış {}", t.format("%d.%m.%Y")),
                None => "henüz oynanmadı".to_string(),
            }
            .into(),
        })
        .collect();
    if items.is_empty() {
        // Geliştirme önizlemesi: gerçek veri yoksa örnek paketler
        for (n, v) in [("Hayatta Kalma", "1.21.11 · Fabric"), ("Yaratıcı Dünya", "1.21.1 · NeoForge"), ("Mini Oyunlar", "26.2 · Fabric")] {
            items.push(InstanceItem { id: n.into(), name: n.into(), detail: format!("Minecraft {v}").into(), played: "2 gün önce".into() });
        }
    }
    items
}

fn setup(app: &App) {
    app.set_instances(ModelRc::new(VecModel::from(load_items())));
    app.set_greeting(SharedString::from("İyi akşamlar"));
    app.on_play(|id| println!("oyna: {id}"));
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
fn screenshot(path: &str, w: u32, h: u32) {
    let win = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(win.clone()))).unwrap();
    let app = App::new().unwrap();
    setup(&app);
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
        screenshot(&path, w, h);
        return;
    }
    let app = App::new().unwrap();
    setup(&app);
    app.run().unwrap();
}
