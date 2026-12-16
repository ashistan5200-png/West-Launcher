//! Başlangıç ve kapanış işleri: günlük, göç, güncelleme denetimi, başlangıç sayfası, bağlantılar, Discord.
//! Klasik uygulamadaki `src-tauri/src/lib.rs::run` ve `setup` ile aynı sırayı izler.

use crate::host::Services;
use crate::App;
use slint::ComponentHandle;
use std::time::Duration;

/// Komut satırından gelen başlatma seçenekleri
#[derive(Default, Clone)]
pub struct LaunchArgs {
    pub minimized: bool,
    /// `westclient://` bağlantıları
    pub urls: Vec<String>,
}

/// `App::new`'den önce çağrılır: konsola ve `launcher.log` dosyasına günlük
pub fn init_logging() {
    crate::platform::early_init();
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .with_ansi(false)
        .with_writer(west_core::logfile::Tee::init)
        .try_init();
}

/// Başlangıç sayfasının satır numarası: "/"→0, "/library"→1, "/browse"→2
pub fn start_page_index(p: &str) -> i32 {
    match p {
        "/library" => 1,
        "/browse" => 2,
        _ => 0,
    }
}

/// Discord durumundaki sayfa anahtarı (`discord_page` ile aynı sözlük)
fn discord_key(index: i32) -> &'static str {
    match index {
        1 => "library",
        2 => "browse",
        _ => "home",
    }
}

/// Arayüz kurulduktan sonra bir kez çağrılır
pub fn startup(svc: &Services, args: &LaunchArgs) {
    let state = svc.state;
    // Paket klasörleri paketin adını taşısın; önceki sürümde bir mod avı yarıda kaldıysa kapatılan modları geri aç
    west_core::paths::migrate_layout(&state.paths);
    west_core::crash::bisect::restore_all(&state.paths.instances());

    west_core::livemods::set_app(&svc.app);
    west_core::commands::updater::spawn_background(svc.app.clone());
    west_core::commands::content::spawn_pack_update_check(svc.app.clone());

    // Çöp Kutusu'nda 30 günü dolan paketleri kalıcı sil
    let paths = state.paths.clone();
    std::thread::spawn(move || {
        west_core::instance::InstanceManager::new(&paths).trash_clean_expired();
    });
    // Son oynanan paketin dosyalarını belleğe al: "Oyna" daha çabuk açılır
    let (http, paths) = (state.http.clone(), state.paths.clone());
    svc.rt.spawn(async move {
        tokio::time::sleep(Duration::from_secs(4)).await;
        west_core::prewarm::warm(http, paths).await;
    });

    let s = svc.settings();
    crate::i18n::apply_lang(&s.language);
    let page = start_page_index(&s.start_page);
    if s.discord_rpc {
        west_core::commands::settings::discord_page(state, discord_key(page).into());
    }
    let minimized = args.minimized;
    let _ = svc.ui.upgrade_in_event_loop(move |app: App| {
        app.set_page(page);
        if minimized {
            app.window().set_minimized(true);
        }
    });

    // Bağlantılar: ikinci başlatmalar dinleyiciye, açılıştaki bağlantılar doğrudan işlenir
    crate::single::serve(svc.app.clone());
    for u in &args.urls {
        west_core::commands::invite::handle(&svc.app, u);
    }

    #[cfg(target_os = "macos")]
    {
        let app = svc.app.clone();
        crate::platform::macos::set_ready(move |u| west_core::commands::invite::handle(&app, &u));
    }
    crate::platform::register_scheme();
    crate::platform::init_notifications();
    remove_old_install();
}

/// "West Launcher" adıyla kurulmuş eski sürümü sessizce kaldırır (yalnızca Windows). Kullanıcı verileri ayrı klasörde olduğu için korunur.
#[cfg(windows)]
fn remove_old_install() {
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(15));
        let Some(local) = std::env::var_os("LOCALAPPDATA") else { return };
        let old = std::path::Path::new(&local).join("West Launcher");
        let un = old.join("uninstall.exe");
        let me = std::env::current_exe().ok();
        if !un.exists() || me.map(|m| m.starts_with(&old)).unwrap_or(true) {
            return;
        }
        tracing::info!("eski West Launcher kurulumu kaldırılıyor: {}", old.display());
        use std::os::windows::process::CommandExt;
        let _ = std::process::Command::new(&un).arg("/S").creation_flags(0x0800_0000).spawn();
    });
}

#[cfg(not(windows))]
fn remove_old_install() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_pages() {
        assert_eq!(start_page_index("/"), 0);
        assert_eq!(start_page_index("/library"), 1);
        assert_eq!(start_page_index("/browse"), 2);
        assert_eq!(start_page_index("???"), 0);
    }
}
