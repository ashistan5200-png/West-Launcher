//! Ana sayfa özeti: kaldığın dünyalar, kayıtlı sunucular ve bu haftaki oyun süresi.
//! Yalnızca diskten okur (ağ yok); tüm paketleri tarar ama dünya boyutu gibi pahalı şeyleri hesaplamaz.

use crate::instance::{Instance, InstanceManager};
use crate::paths::Paths;
use base64::Engine;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentWorld {
    pub instance_id: String,
    pub instance_name: String,
    pub folder: String,
    /// Unix saniye
    pub last_played: i64,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SavedServer {
    pub instance_id: String,
    pub instance_name: String,
    pub name: String,
    pub address: String,
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekPlay {
    /// Son 7 gün, en eskiden bugüne; saniye
    pub days: Vec<u64>,
    pub total: u64,
    /// Bu hafta en çok oynanan paket
    pub top_instance: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeSummary {
    pub worlds: Vec<RecentWorld>,
    pub servers: Vec<SavedServer>,
    pub week: WeekPlay,
}

/// Oturum kaydı (playlog.json): ana sayfadaki "bu hafta" için
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct PlayEntry {
    pub at: i64,
    pub secs: u64,
    pub id: String,
}

fn playlog_path(paths: &Paths) -> std::path::PathBuf {
    paths.config().join("playlog.json")
}

pub(crate) fn playlog(paths: &Paths) -> Vec<PlayEntry> {
    std::fs::read(playlog_path(paths)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// Biten oturumu kaydeder; yıllık özet (Wrapped) için iki yıldan uzun saklanır.
pub fn log_session(paths: &Paths, id: &str, secs: u64) {
    if secs < 30 {
        return;
    }
    let p = playlog_path(paths);
    let mut log: Vec<PlayEntry> = std::fs::read(&p).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let now = chrono::Utc::now().timestamp();
    log.retain(|e| now - e.at < 800 * 86400);
    log.push(PlayEntry { at: now, secs, id: id.to_string() });
    if let Ok(b) = serde_json::to_vec(&log) {
        let _ = std::fs::write(p, b);
    }
}

fn week(paths: &Paths, insts: &[Instance]) -> WeekPlay {
    let log = playlog(paths);
    // Yerel saatle gün sınırları
    let today = chrono::Local::now().date_naive();
    let mut days = vec![0u64; 7];
    let mut per: std::collections::HashMap<&str, u64> = Default::default();
    for e in &log {
        let Some(t) = chrono::DateTime::from_timestamp(e.at, 0) else { continue };
        let d = t.with_timezone(&chrono::Local).date_naive();
        let ago = (today - d).num_days();
        if (0..7).contains(&ago) {
            days[6 - ago as usize] += e.secs;
            *per.entry(e.id.as_str()).or_default() += e.secs;
        }
    }
    let top_instance = per.into_iter().max_by_key(|(_, s)| *s).and_then(|(id, _)| insts.iter().find(|i| i.id == id).map(|i| i.name.clone()));
    WeekPlay { total: days.iter().sum(), days, top_instance }
}

fn mtime(p: &Path) -> i64 {
    std::fs::metadata(p).ok().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn png_data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

fn recent_worlds(paths: &Paths, insts: &[Instance], max: usize) -> Vec<RecentWorld> {
    let mut out = Vec::new();
    for i in insts {
        let Ok(rd) = std::fs::read_dir(paths.instance_game_dir(&i.id).join("saves")) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let level = p.join("level.dat");
            if !level.exists() {
                continue;
            }
            out.push(RecentWorld {
                instance_id: i.id.clone(),
                instance_name: i.name.clone(),
                folder: e.file_name().to_string_lossy().to_string(),
                last_played: mtime(&level),
                icon: None,
            });
        }
    }
    out.sort_by_key(|w| std::cmp::Reverse(w.last_played));
    out.truncate(max);
    // Simge yalnızca gösterilecekler için okunur
    for w in &mut out {
        let icon = paths.instance_game_dir(&w.instance_id).join("saves").join(&w.folder).join("icon.png");
        w.icon = std::fs::read(icon).ok().filter(|b| b.len() < 256 * 1024).map(|b| png_data_url(&b));
    }
    out
}

/// Paketlerin servers.dat dosyalarındaki sunucular; son oynanan paketten başlayarak, adrese göre tekil.
fn saved_servers(paths: &Paths, insts: &[Instance], max: usize) -> Vec<SavedServer> {
    let mut out: Vec<SavedServer> = Vec::new();
    for i in insts {
        let Ok(bytes) = std::fs::read(paths.instance_game_dir(&i.id).join("servers.dat")) else { continue };
        for s in parse_servers(&bytes) {
            let key = s.ip.trim().to_ascii_lowercase();
            if key.is_empty() || out.iter().any(|o| o.address.to_ascii_lowercase() == key) {
                continue;
            }
            let icon = s.icon.filter(|b| b.len() < 64 * 1024).map(|b| format!("data:image/png;base64,{b}"));
            out.push(SavedServer { instance_id: i.id.clone(), instance_name: i.name.clone(), name: s.name, address: s.ip.trim().to_string(), icon });
            if out.len() >= max {
                return out;
            }
        }
    }
    out
}

pub fn summary(paths: &Paths) -> HomeSummary {
    let insts: Vec<Instance> = InstanceManager::new(paths).list().unwrap_or_default().into_iter().filter(|i| !i.is_template).collect();
    HomeSummary { worlds: recent_worlds(paths, &insts, 4), servers: saved_servers(paths, &insts, 4), week: week(paths, &insts) }
}

// ───────── servers.dat (sıkıştırılmamış NBT) okuyucu ─────────

#[derive(Debug, Default, PartialEq)]
struct ServerEntry {
    name: String,
    ip: String,
    icon: Option<String>,
}

struct Nbt<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Nbt<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let s = self.b.get(self.i..self.i.checked_add(n)?)?;
        self.i += n;
        Some(s)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|s| s[0])
    }
    fn i32(&mut self) -> Option<i32> {
        self.take(4).map(|s| i32::from_be_bytes([s[0], s[1], s[2], s[3]]))
    }
    fn str(&mut self) -> Option<String> {
        let l = self.take(2).map(|s| u16::from_be_bytes([s[0], s[1]]) as usize)?;
        // Modified UTF-8: sunucu adlarında yeterli
        self.take(l).map(|s| String::from_utf8_lossy(s).into_owned())
    }
    /// Etiket yükünü atla
    fn skip(&mut self, tag: u8, depth: u8) -> Option<()> {
        if depth > 32 {
            return None;
        }
        match tag {
            1 => self.take(1).map(|_| ()),
            2 => self.take(2).map(|_| ()),
            3 | 5 => self.take(4).map(|_| ()),
            4 | 6 => self.take(8).map(|_| ()),
            7 => {
                let n = self.i32()?.max(0) as usize;
                self.take(n).map(|_| ())
            }
            8 => self.str().map(|_| ()),
            9 => {
                let t = self.u8()?;
                let n = self.i32()?.max(0);
                for _ in 0..n {
                    self.skip(t, depth + 1)?;
                }
                Some(())
            }
            10 => loop {
                let t = self.u8()?;
                if t == 0 {
                    return Some(());
                }
                self.str()?;
                self.skip(t, depth + 1)?;
            },
            11 => {
                let n = self.i32()?.max(0) as usize;
                self.take(n.checked_mul(4)?).map(|_| ())
            }
            12 => {
                let n = self.i32()?.max(0) as usize;
                self.take(n.checked_mul(8)?).map(|_| ())
            }
            _ => None,
        }
    }
    fn server(&mut self) -> Option<ServerEntry> {
        let mut s = ServerEntry::default();
        loop {
            let t = self.u8()?;
            if t == 0 {
                return Some(s);
            }
            let key = self.str()?;
            if t == 8 && matches!(key.as_str(), "name" | "ip" | "icon") {
                let v = self.str()?;
                match key.as_str() {
                    "name" => s.name = v,
                    "ip" => s.ip = v,
                    _ => s.icon = Some(v),
                }
            } else {
                self.skip(t, 1)?;
            }
        }
    }
}

fn parse_servers(bytes: &[u8]) -> Vec<ServerEntry> {
    let mut r = Nbt { b: bytes, i: 0 };
    let mut out = Vec::new();
    let res: Option<()> = (|| {
        if r.u8()? != 10 {
            return None;
        }
        r.str()?;
        loop {
            let t = r.u8()?;
            if t == 0 {
                return Some(());
            }
            let key = r.str()?;
            if t == 9 && key == "servers" {
                let et = r.u8()?;
                let n = r.i32()?.max(0);
                for _ in 0..n {
                    if et == 10 {
                        out.push(r.server()?);
                    } else {
                        r.skip(et, 1)?;
                    }
                }
            } else {
                r.skip(t, 0)?;
            }
        }
    })();
    let _ = res;
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(o: &mut Vec<u8>, v: &str) {
        o.extend_from_slice(&(v.len() as u16).to_be_bytes());
        o.extend_from_slice(v.as_bytes());
    }

    #[test]
    fn reads_vanilla_servers_dat() {
        let mut o = vec![0x0A];
        s(&mut o, "");
        o.push(0x09);
        s(&mut o, "servers");
        o.push(0x0A);
        o.extend_from_slice(&2i32.to_be_bytes());
        for (name, ip) in [("Hypixel", "mc.hypixel.net"), ("Sonoyuncu", "play.sonoyuncu.network")] {
            o.push(0x01);
            s(&mut o, "hidden");
            o.push(0);
            o.push(0x08);
            s(&mut o, "name");
            s(&mut o, name);
            o.push(0x08);
            s(&mut o, "ip");
            s(&mut o, ip);
            o.push(0x00);
        }
        o.push(0x00);
        let v = parse_servers(&o);
        assert_eq!(v.len(), 2);
        assert_eq!(v[1].ip, "play.sonoyuncu.network");
        assert_eq!(v[0].name, "Hypixel");
        // Bozuk dosya: panik yok, okunabilenler döner
        assert!(parse_servers(&o[..20]).is_empty());
        assert!(parse_servers(&[]).is_empty());
    }
}
