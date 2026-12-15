//! Çekirdeğin (west-core) arayüzle konuştuğu yer: olaylar Slint penceresine, işler tokio'ya gider.
//! `emit_json` yalnızca dağıtıcıdır; olaylar ilgili modülün işleyicisine yönlendirilir.

use crate::i18n::tr;
use crate::App;
use serde_json::Value;
use slint::{ComponentHandle, Weak};
use std::path::PathBuf;
use west_core::host::{Host, WindowCmd};
use west_core::state::AppState;

pub use crate::svc::Services;

pub(crate) struct SlintHost {
    pub(crate) state: &'static AppState,
    pub(crate) ui: Weak<App>,
}

/// Olayı arayüz iş parçacığında modül işleyicisine ver
fn dispatch(ui: &Weak<App>, f: impl FnOnce(&App) + Send + 'static) {
    let _ = ui.upgrade_in_event_loop(move |app| f(&app));
}

impl Host for SlintHost {
    fn emit_json(&self, event: &str, payload: Value) {
        match event {
            "progress" => {
                let cur = payload["current"].as_u64().unwrap_or(0) as f32;
                let tot = payload["total"].as_u64().unwrap_or(0).max(1) as f32;
                let stage = payload["stage"].as_str().unwrap_or("").to_string();
                let msg = payload["message"].as_str().map(str::to_string);
                let done = stage == "done";
                dispatch(&self.ui, move |app| {
                    app.set_busy(!done);
                    app.set_progress(if done { 1.0 } else { cur / tot });
                    app.set_status(if done { crate::i18n::tr("Hazır").into() } else { msg.unwrap_or_else(|| stage_label(&stage)).into() });
                });
            }
            "game-exit" => {
                dispatch(&self.ui, move |app| {
                    app.set_busy(false);
                    app.set_status("".into());
                    crate::reload(app);
                    crate::home::load(app.as_weak());
                    crate::ashi::on_game_exit(app, payload.clone());
                    crate::detail::on_game_exit(app, payload);
                });
            }
            "game-log" => dispatch(&self.ui, move |app| crate::detail::on_game_log(app, payload)),
            "ms-login" => {
                let status = payload["status"].as_str().unwrap_or("").to_string();
                let user = payload["username"].as_str().unwrap_or("").to_string();
                let msg = payload["message"].as_str().unwrap_or("").to_string();
                dispatch(&self.ui, move |app| {
                    app.set_acc_code("".into());
                    app.set_acc_msg(match status.as_str() {
                        "done" => crate::i18n::trf("{0} olarak giriş yapıldı.", &[&user]),
                        "error" => msg,
                        _ => String::new(),
                    }.into());
                    crate::accounts::push(app);
                });
            }
            "update-status" => dispatch(&self.ui, move |app| crate::update::on_status(app, payload)),
            "west-invite" | "west-play" => {
                let ev = event.to_string();
                dispatch(&self.ui, move |app| crate::deeplink::on_event(app, &ev, payload));
            }
            "ashi" => dispatch(&self.ui, move |app| crate::ashi::on_event(app, payload)),
            "screenshot-thumb" | "screenshot-taken" => {
                let ev = event.to_string();
                dispatch(&self.ui, move |app| crate::gallery::on_event(app, &ev, payload));
            }
            "live-relaunch" | "live-relaunched" => {
                let ev = event.to_string();
                dispatch(&self.ui, move |app| crate::detail::on_live(app, &ev, payload));
            }
            other => tracing::debug!("işlenmeyen olay: {other}"),
        }
    }
    fn app_state(&self) -> &AppState {
        self.state
    }
    fn window(&self, cmd: WindowCmd) {
        let _ = self.ui.upgrade_in_event_loop(move |app| {
            let w = app.window();
            match cmd {
                WindowCmd::Minimize => w.set_minimized(true),
                WindowCmd::Hide => w.hide().unwrap_or(()),
                WindowCmd::Show => {
                    let _ = w.show();
                    w.set_minimized(false);
                }
                WindowCmd::Focus => {
                    use slint::winit_030::WinitWindowAccessor;
                    w.with_winit_window(|ww| {
                        ww.set_minimized(false);
                        ww.focus_window();
                    });
                }
            }
        });
    }
    fn copy_png(&self, png: &[u8]) -> Result<(), String> {
        let img = image::load_from_memory(png).map_err(|e| e.to_string())?.to_rgba8();
        let data = arboard::ImageData { width: img.width() as usize, height: img.height() as usize, bytes: std::borrow::Cow::Owned(img.into_raw()) };
        arboard::Clipboard::new().and_then(|mut c| c.set_image(data)).map_err(|e| e.to_string())
    }
    fn notify(&self, title: &str, body: &str) {
        let (t, b) = (title.to_string(), body.to_string());
        std::thread::spawn(move || {
            let _ = notify_rust::Notification::new().summary(&t).body(&b).show();
        });
    }
    fn resource_dir(&self) -> PathBuf {
        resource_dir()
    }
    fn exit(&self, _code: i32) {
        let _ = slint::quit_event_loop();
    }
}

fn stage_label(stage: &str) -> String {
    match stage {
        "manifest" => tr("Sürüm bilgisi alınıyor…"),
        "libraries" => tr("Kütüphaneler indiriliyor…"),
        "assets" => tr("Oyun dosyaları indiriliyor…"),
        "natives" => tr("Yerel dosyalar çıkarılıyor…"),
        "java" => tr("Java hazırlanıyor…"),
        "loader" => tr("Mod yükleyici kuruluyor…"),
        _ => tr("Hazırlanıyor…"),
    }
}

/// Çekirdeğin çalışan oyun kaydı (tek doğruluk kaynağı: Ashi avları ve canlı yeniden başlatmalar da burada görünür)
static STATE: std::sync::OnceLock<&'static AppState> = std::sync::OnceLock::new();

pub fn set_state(s: &'static AppState) {
    let _ = STATE.set(s);
}

/// Başlatma hazırlığı süren paketler (çift tıklamayı engeller; oyun henüz çekirdeğin kaydında değil)
static LAUNCHING: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Çalışan oyunların paket kimlikleri
pub fn running_ids() -> Vec<String> {
    STATE.get().map(|s| s.running.lock().keys().cloned().collect()).unwrap_or_default()
}

/// Uygulama durumundaki yollar (dizinli; her çağrıda diski taramaz)
pub fn paths() -> west_core::paths::Paths {
    match STATE.get() {
        Some(s) => s.paths.clone(),
        None => west_core::paths::Paths::new(west_core::paths::Paths::default_root()),
    }
}

pub fn is_running(id: &str) -> bool {
    STATE.get().is_some_and(|s| s.running.lock().contains_key(id))
}

/// Başlatma işaretini koyar; zaten başlatılıyorsa false
pub fn begin_launch(id: &str) -> bool {
    let mut l = LAUNCHING.lock().unwrap();
    if l.iter().any(|r| r == id) {
        return false;
    }
    l.push(id.to_string());
    true
}

pub fn end_launch(id: &str) {
    LAUNCHING.lock().unwrap().retain(|r| r != id);
}

fn has_companion(p: &std::path::Path) -> bool {
    p.join("companion").is_dir()
}

/// Kaynak klasörü: `companion/` içeren ilk aday (exe klasörü, macOS paketi, deb, AppImage, geliştirme çalışma alanı)
pub fn resource_dir() -> PathBuf {
    let exe = std::env::current_exe().unwrap_or_default();
    let dir = exe.parent().map(|d| d.to_path_buf()).unwrap_or_default();
    let mut c: Vec<PathBuf> = vec![dir.clone(), dir.join("../Resources"), dir.join("../lib/west-client"), dir.join("../lib/West Client")];
    if let Ok(appdir) = std::env::var("APPDIR") {
        c.push(PathBuf::from(appdir).join("usr/lib/west-client"));
    }
    // geliştirme: çalışma alanı kökünü bul (Cargo.toml içinde [workspace])
    let mut up = Some(dir.as_path());
    while let Some(d) = up {
        if std::fs::read_to_string(d.join("Cargo.toml")).map(|s| s.contains("[workspace]")).unwrap_or(false) {
            c.push(d.join("src-tauri/resources"));
            break;
        }
        up = d.parent();
    }
    c.into_iter().find(|p| has_companion(p)).unwrap_or(dir)
}
