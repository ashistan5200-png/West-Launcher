//! Tek örnek: ikinci başlatma birincisine iletilir.
//!
//! Birincil örnek yerel bir yuva dinler (Windows ve Linux'ta ad alanlı, macOS'ta veri klasöründe dosya).
//! İkinci örnek bağlanır, tek satır JSON yollar (`{"urls":[...],"focus":true}`) ve çıkar.

use interprocess::local_socket::{prelude::*, GenericFilePath, GenericNamespaced, Listener, ListenerOptions, Stream};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::Mutex;
use west_core::host::{AppHandle, WindowCmd};

pub enum Claim {
    /// Bu süreç birincil örnek
    Primary,
    /// İstek birincil örneğe iletildi; çıkılmalı
    Forwarded,
}

/// Birincil örneğe yollanan ileti
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Message {
    #[serde(default)]
    pub urls: Vec<String>,
    #[serde(default)]
    pub focus: bool,
}

static LISTENER: Mutex<Option<Listener>> = Mutex::new(None);

/// Kullanıcıya özgü yuva adı (FNV-1a ile kullanıcı adından)
pub fn socket_id() -> String {
    let user = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).unwrap_or_default();
    let mut h: u64 = 0xcbf29ce484222325;
    for b in user.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("west-client-{h:016x}")
}

/// Ad alanı desteklenmiyorsa (macOS) yuva dosyası veri klasöründe durur
fn name_for(id: &str) -> std::io::Result<interprocess::local_socket::Name<'static>> {
    if GenericNamespaced::is_supported() {
        id.to_string().to_ns_name::<GenericNamespaced>()
    } else {
        let dir = west_core::paths::Paths::default_root();
        let _ = std::fs::create_dir_all(&dir);
        dir.join(format!("{id}.sock")).to_string_lossy().to_string().to_fs_name::<GenericFilePath>()
    }
}

fn sock_file(id: &str) -> Option<std::path::PathBuf> {
    (!GenericNamespaced::is_supported()).then(|| west_core::paths::Paths::default_root().join(format!("{id}.sock")))
}

fn send(id: &str, msg: &Message) -> std::io::Result<()> {
    let mut s = Stream::connect(name_for(id)?)?;
    let mut line = serde_json::to_string(msg).map_err(std::io::Error::other)?;
    line.push('\n');
    s.write_all(line.as_bytes())?;
    s.flush()
}

/// Adlı yuvayı talep eder: dinleyen biri varsa iletiyi ona yollar, yoksa dinleyiciyi kurup döndürür
fn claim(id: &str, msg: &Message) -> Result<Option<Listener>, std::io::Error> {
    if send(id, msg).is_ok() {
        return Ok(None);
    }
    let mut retried = false;
    loop {
        match ListenerOptions::new().name(name_for(id)?).create_sync() {
            Ok(l) => return Ok(Some(l)),
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                // Eski yuva dosyası (çökmüş süreçten kalan) ya da aynı anda başlayan başka örnek
                if !retried {
                    retried = true;
                    if let Some(f) = sock_file(id) {
                        // Canlı bir dinleyici varsa dosyayı silme: önce bağlanmayı dene
                        std::thread::sleep(std::time::Duration::from_millis(100));
                        if send(id, msg).is_ok() {
                            return Ok(None);
                        }
                        let _ = std::fs::remove_file(f);
                    } else {
                        std::thread::sleep(std::time::Duration::from_millis(200));
                        if send(id, msg).is_ok() {
                            return Ok(None);
                        }
                    }
                    continue;
                }
                return Err(e);
            }
            Err(e) => return Err(e),
        }
    }
}

/// Birincil örneği talep eder; varsa urls'i ona yollar
pub fn claim_or_forward(urls: &[String]) -> Claim {
    let msg = Message { urls: urls.to_vec(), focus: true };
    match claim(&socket_id(), &msg) {
        Ok(None) => Claim::Forwarded,
        Ok(Some(l)) => {
            *LISTENER.lock().unwrap() = Some(l);
            Claim::Primary
        }
        Err(e) => {
            // Tek örnek denetimi çalışmazsa uygulama yine de açılır
            tracing::warn!("tek örnek yuvası kurulamadı: {e}");
            Claim::Primary
        }
    }
}

/// Çıkışta dinleyiciyi bırakır ve (macOS) yuva dosyasını siler; sonraki başlatma birincil olur
pub fn shutdown() {
    drop(LISTENER.lock().unwrap().take());
    if let Some(f) = sock_file(&socket_id()) {
        let _ = std::fs::remove_file(f);
    }
}

/// Dinleyiciyi arka plan iş parçacığında çalıştırır; her ileti için `handler` çağrılır
fn run(l: Listener, handler: impl Fn(Message) + Send + Sync + 'static) {
    let handler = std::sync::Arc::new(handler);
    let spawned = std::thread::Builder::new()
        .name("single-instance".into())
        .spawn(move || {
            for conn in l.incoming().flatten() {
                // Her bağlantı kendi iş parçacığında ve süre sınırıyla okunur: sessiz bir istemci diğerlerini tutamaz
                let h = handler.clone();
                std::thread::spawn(move || {
                    let (tx, rx) = std::sync::mpsc::channel();
                    std::thread::spawn(move || {
                        let mut line = String::new();
                        let ok = BufReader::new(conn).take(64 * 1024).read_line(&mut line).is_ok();
                        let _ = tx.send(ok.then_some(line));
                    });
                    if let Ok(Some(line)) = rx.recv_timeout(std::time::Duration::from_secs(2)) {
                        if let Ok(m) = serde_json::from_str::<Message>(line.trim()) {
                            h(m);
                        }
                    }
                });
            }
        })
        ;
    if let Err(e) = spawned {
        tracing::warn!("tek örnek iş parçacığı başlatılamadı: {e}");
    }
}

/// Birincil örnekte: gelen iletileri uygulamaya bağlar (bağlantı → davet/oyna, aksi halde pencereyi öne getir)
pub fn serve(app: AppHandle) {
    let Some(l) = LISTENER.lock().unwrap().take() else { return };
    run(l, move |m| {
        let mut any = false;
        for u in m.urls.iter().filter(|u| u.starts_with("westclient://")) {
            west_core::commands::invite::handle(&app, u);
            any = true;
        }
        if !any || m.focus {
            app.0.window(WindowCmd::Show);
            app.0.window(WindowCmd::Focus);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn message_exchange() {
        let id = format!("west-client-test-{}", std::process::id());
        let msg = Message { urls: vec!["westclient://katil/ABCD1234".into()], focus: true };
        // ilk talep birincil olur
        let l = claim(&id, &msg).unwrap().expect("birincil olmalı");
        let (tx, rx) = mpsc::channel();
        run(l, move |m| {
            let _ = tx.send(m);
        });
        // ikinci talep iletiyi yollar ve birincil olmaz
        assert!(claim(&id, &msg).unwrap().is_none());
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), msg);
        let plain = Message { urls: vec![], focus: true };
        assert!(claim(&id, &plain).unwrap().is_none());
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), plain);
    }

    #[test]
    fn bad_input_ignored() {
        let id = format!("west-client-bad-{}", std::process::id());
        let l = claim(&id, &Message::default()).unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        run(l, move |m| {
            let _ = tx.send(m);
        });
        let mut s = Stream::connect(name_for(&id).unwrap()).unwrap();
        s.write_all(b"not json\n").unwrap();
        drop(s);
        send(&id, &Message { urls: vec![], focus: false }).unwrap();
        // bozuk satır atlanır, sonraki ileti gelir
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Message::default());
    }

    #[test]
    fn id_is_stable() {
        assert_eq!(socket_id(), socket_id());
        assert!(socket_id().starts_with("west-client-"));
    }
}
