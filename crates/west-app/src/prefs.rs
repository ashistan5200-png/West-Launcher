//! Yalnızca Rust arayüzünün kullandığı küçük durum deposu: `<veri klasörü>/west-app.json` (atomik yazım).
//! Kullanılan anahtarlar: home.layout, tour.done, palette.recent, ashi.perch, photo.firstRun, skinedit.firstRun

use serde::{de::DeserializeOwned, Serialize};
use serde_json::{Map, Value};
use std::path::PathBuf;
use std::sync::Mutex;

static STORE: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

fn file() -> PathBuf {
    west_core::paths::Paths::default_root().join("west-app.json")
}

fn with<R>(f: impl FnOnce(&mut Map<String, Value>) -> R) -> R {
    let mut g = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(|| {
        std::fs::read_to_string(file()).ok().and_then(|s| serde_json::from_str::<Map<String, Value>>(&s).ok()).unwrap_or_default()
    });
    f(m)
}

pub fn get<T: DeserializeOwned>(key: &str) -> Option<T> {
    with(|m| m.get(key).cloned()).and_then(|v| serde_json::from_value(v).ok())
}

pub fn set<T: Serialize>(key: &str, value: &T) {
    let Ok(v) = serde_json::to_value(value) else { return };
    let snapshot = with(|m| {
        m.insert(key.to_string(), v);
        serde_json::to_string_pretty(m).unwrap_or_default()
    });
    write_atomic(&snapshot);
}

fn write_atomic(s: &str) {
    let path = file();
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, s).is_ok() && std::fs::rename(&tmp, &path).is_err() {
        // Windows: hedef varsa rename başarısız olabilir
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::rename(&tmp, &path);
    }
}
