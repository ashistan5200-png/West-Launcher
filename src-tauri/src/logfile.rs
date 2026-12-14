//! Launcher günlüğü: konsola yazılanlar aynı zamanda `Ayarlar/launcher.log` dosyasına da yazılır.
//! Açılış süreleri ("açılış süresi …"), önbellek ısıtma ve hatalar burada görünür. Dosya 2 MB'ı geçerse
//! bir sonraki açılışta başa sarılır.

use std::fs::File;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

static FILE: OnceLock<Mutex<Option<File>>> = OnceLock::new();
const MAX_BYTES: u64 = 2_000_000;

/// Günlük dosyasının yolu
pub fn path(root: &Path) -> PathBuf {
    crate::paths::config_dir(root).join("launcher.log")
}

/// Her günlük satırı için oluşturulan yazıcı: konsol + dosya
pub struct Tee;

impl Tee {
    pub fn init() -> Tee {
        FILE.get_or_init(|| {
            let p = path(&crate::paths::Paths::default_root());
            if let Some(dir) = p.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let big = std::fs::metadata(&p).map(|m| m.len() > MAX_BYTES).unwrap_or(false);
            let mut opts = std::fs::OpenOptions::new();
            opts.create(true);
            if big { opts.write(true).truncate(true) } else { opts.append(true) };
            // Açılamazsa (salt okunur disk vb.) geçici bir dosyaya düşer; günlük hiçbir zaman uygulamayı durdurmaz
            // (o da olmazsa yalnızca konsola yazılır)
            Mutex::new(opts.open(&p).or_else(|_| File::create(std::env::temp_dir().join("west-launcher.log"))).ok())
        });
        Tee
    }
}

impl Write for Tee {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stdout().write_all(buf);
        if let Some(f) = FILE.get() {
            if let Ok(mut f) = f.lock() {
                if let Some(f) = f.as_mut() {
                    let _ = f.write_all(buf);
                }
            }
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stdout().flush();
        if let Some(f) = FILE.get() {
            if let Ok(mut f) = f.lock() {
                if let Some(f) = f.as_mut() {
                    let _ = f.flush();
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn log_path_is_inside_config_dir() {
        let p = super::path(std::path::Path::new("/x"));
        assert!(p.ends_with("Ayarlar/launcher.log"));
    }
}
