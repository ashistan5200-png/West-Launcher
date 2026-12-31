//! Wrapped: yılın oyun özeti. Yalnızca bu bilgisayardaki kayıtlardan hesaplanır, hiçbir yere gönderilmez.
//!
//! Günlük süreler iki kaynaktan gelir: launcher'ın oturum kaydı (playlog.json) ve oyun içi modun
//! west-stats.json dosyası. Minecraft'ın dünya istatistikleri ve toplam süreler ise yıla göre ayrılmaz;
//! her oturum sonunda sayaçların o yılki son hâli wrapped.json'a yazılır ve yılın payı, bir önceki yılın
//! son hâli çıkarılarak bulunur.

use crate::home::PlayEntry;
use crate::instance::{Instance, InstanceManager};
use crate::paths::Paths;
use chrono::{DateTime, Datelike, Local, NaiveDate, Timelike};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

type Counts = BTreeMap<String, u64>;

/// Sayaçların bir andaki hâli (hepsi "baştan beri")
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Totals {
    /// Paket kimliği → oynama süresi (sn)
    packs: Counts,
    /// Paket kimliği → adı (paket silinse de özet adını bilsin)
    names: BTreeMap<String, String>,
    /// "paket/dünya adı" → süre (sn)
    worlds: Counts,
    /// Sunucu adresi → süre (sn), paket başına
    servers: BTreeMap<String, Counts>,
    /// "paket/klasör" → dünya istatistikleri ("custom:deaths", "mined:minecraft:stone" …)
    stats: BTreeMap<String, Counts>,
    /// "paket/klasör/uuid" → aynı dünyada oynayan başka birinin süresi (sn)
    mates: Counts,
    /// Oyuncu kimliği → adı. Oyun adları bir ay sonra unutur, özet unutmasın.
    people: BTreeMap<String, String>,
    /// Bu bilgisayardaki oyuncunun kimliği (en çok oynadığı dünyadan)
    me: String,
}

/// Sayaçlar hiç geriye gitmez: dünya silinse de o yıl yapılanlar özetten düşmez
fn raise(into: &mut Counts, from: Counts) {
    for (k, v) in from {
        let e = into.entry(k).or_default();
        *e = (*e).max(v);
    }
}

impl Totals {
    fn raise(&mut self, o: Totals) {
        raise(&mut self.packs, o.packs);
        raise(&mut self.worlds, o.worlds);
        raise(&mut self.mates, o.mates);
        self.names.extend(o.names);
        self.people.extend(o.people);
        if !o.me.is_empty() {
            self.me = o.me;
        }
        for (k, v) in o.servers {
            raise(self.servers.entry(k).or_default(), v);
        }
        for (k, v) in o.stats {
            raise(self.stats.entry(k).or_default(), v);
        }
    }
}

type Book = BTreeMap<i32, Totals>;

#[derive(Debug, Clone, Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Place {
    pub name: String,
    pub secs: u64,
    pub server: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorldStats {
    pub distance_cm: u64,
    pub jumps: u64,
    pub deaths: u64,
    pub kills: u64,
    /// Yalnızca oyuncu tipini bulmak için; ekranda gösterilmez
    pub mined: u64,
    pub crafted: u64,
    /// İstatistik tutulan dünyalarda geçen süre (sn)
    pub secs: u64,
    pub mobs: Vec<Named>,
    /// Oyuncuyu en çok öldüren
    pub nemesis: Option<Named>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Mate {
    pub name: String,
    pub secs: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Wrapped {
    pub year: i32,
    /// Oyundaki adı; oyun kaydında yoksa boş
    pub player: String,
    /// Aynı dünyada oynadığı kişiler, en çoktan aza
    pub mates: Vec<Mate>,
    /// Kaydı olan yıllar, yeniden eskiye
    pub years: Vec<i32>,
    pub total: u64,
    /// "2026-12-31" → saniye
    pub days: Counts,
    /// Saat (0-23) → saniye; yalnızca oturum kaydı olan süre
    pub hours: Vec<u64>,
    pub sessions: u64,
    pub longest: u64,
    pub packs: Vec<Named>,
    pub places: Vec<Place>,
    pub stats: WorldStats,
    /// Önceki yılın kaydı yok: dünya sayaçları ve mekân süreleri baştan beri toplamdır
    pub first: bool,
}

fn book_path(paths: &Paths) -> PathBuf {
    paths.config().join("wrapped.json")
}

fn read_json<T: serde::de::DeserializeOwned>(p: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

fn instances(paths: &Paths) -> Vec<Instance> {
    InstanceManager::new(paths).list().unwrap_or_default().into_iter().filter(|i| !i.is_template).collect()
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct ModStats {
    days: Counts,
    worlds: Counts,
    servers: Counts,
}

fn mod_stats(paths: &Paths, id: &str) -> ModStats {
    read_json(&paths.instance_game_dir(id).join("config").join("west-stats.json")).unwrap_or_default()
}

/// Oyunun tuttuğu ad listesi (usercache.json): kimlik → ad
fn known_names(game: &Path) -> BTreeMap<String, String> {
    #[derive(Deserialize)]
    struct Row {
        name: String,
        uuid: String,
    }
    read_json::<Vec<Row>>(&game.join("usercache.json")).unwrap_or_default().into_iter().map(|r| (r.uuid.to_lowercase(), r.name)).collect()
}

/// Bir dünyada tutulan istatistikler: (oyuncu kimliği, sayaçlar), en uzun süre oynayandan başlayarak.
/// İlk sıradaki dünyanın sahibi sayılır.
fn world_stats(world: &Path) -> Vec<(String, Counts)> {
    // 26.x: players/stats, öncesi: stats
    let rd = std::fs::read_dir(world.join("players").join("stats")).or_else(|_| std::fs::read_dir(world.join("stats")));
    let Ok(rd) = rd else { return Vec::new() };
    let mut all = Vec::new();
    for e in rd.flatten() {
        let Some(v) = read_json::<serde_json::Value>(&e.path()) else { continue };
        let Some(groups) = v.get("stats").and_then(|s| s.as_object()) else { continue };
        let mut c = Counts::new();
        for (g, items) in groups {
            let g = g.trim_start_matches("minecraft:");
            let Some(items) = items.as_object() else { continue };
            for (k, n) in items {
                let n = n.as_u64().unwrap_or(0);
                match g {
                    "mined" | "killed" | "killed_by" => *c.entry(format!("{g}:{k}")).or_default() += n,
                    "crafted" => *c.entry("crafted".into()).or_default() += n,
                    "custom" => {
                        let k = k.trim_start_matches("minecraft:");
                        if k.ends_with("_one_cm") && k != "fall_one_cm" {
                            *c.entry("distance".into()).or_default() += n;
                        } else if matches!(k, "jump" | "deaths" | "mob_kills") {
                            c.insert(k.into(), n);
                        } else if matches!(k, "play_time" | "play_one_minute") {
                            c.insert("ticks".into(), n);
                        }
                    }
                    _ => {}
                }
            }
        }
        let who = e.path().file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        all.push((who, c));
    }
    all.sort_by_key(|(_, c)| std::cmp::Reverse(ticks(c)));
    all
}

fn ticks(c: &Counts) -> u64 {
    c.get("ticks").copied().unwrap_or(0)
}

fn totals(paths: &Paths, insts: &[Instance]) -> Totals {
    let mut t = Totals::default();
    let mut longest = 0;
    for i in insts {
        t.packs.insert(i.id.clone(), i.total_play_secs);
        t.names.insert(i.id.clone(), i.name.clone());
        let m = mod_stats(paths, &i.id);
        for (w, s) in m.worlds {
            t.worlds.insert(format!("{}/{w}", i.id), s);
        }
        if !m.servers.is_empty() {
            t.servers.insert(i.id.clone(), m.servers);
        }
        let game = paths.instance_game_dir(&i.id);
        t.people.extend(known_names(&game));
        let Ok(rd) = std::fs::read_dir(game.join("saves")) else { continue };
        for e in rd.flatten() {
            let world = format!("{}/{}", i.id, e.file_name().to_string_lossy());
            let mut all = world_stats(&e.path()).into_iter();
            let Some((owner, s)) = all.next() else { continue };
            if ticks(&s) > longest && t.people.contains_key(&owner) {
                longest = ticks(&s);
                t.me = owner;
            }
            t.stats.insert(world.clone(), s);
            t.mates.extend(all.map(|(who, c)| (format!("{world}/{who}"), ticks(&c) / 20)));
        }
    }
    t
}

/// Oturumu geçtiği saatlere böler: (gün, saat, saniye)
fn spread(end: i64, secs: u64) -> Vec<(NaiveDate, usize, u64)> {
    let mut out = Vec::new();
    let mut at = end - secs.min(48 * 3600) as i64;
    while at < end {
        let Some(t) = DateTime::from_timestamp(at, 0).map(|t| t.with_timezone(&Local)) else { break };
        let step = (3600 - (t.minute() * 60 + t.second()).min(3599) as i64).min(end - at);
        out.push((t.date_naive(), t.hour() as usize, step as u64));
        at += step;
    }
    out
}

/// Paket → gün → süre. Aynı günü iki kaynak da biliyorsa büyük olan alınır (toplanmaz).
fn day_table(paths: &Paths, insts: &[Instance], log: &[PlayEntry]) -> BTreeMap<String, Counts> {
    let mut out: BTreeMap<String, Counts> = BTreeMap::new();
    for e in log {
        let days = out.entry(e.id.clone()).or_default();
        for (d, _, s) in spread(e.at, e.secs) {
            *days.entry(d.to_string()).or_default() += s;
        }
    }
    for i in insts {
        raise(out.entry(i.id.clone()).or_default(), mod_stats(paths, &i.id).days);
    }
    out
}

fn played_in(days: &BTreeMap<String, Counts>, year: i32) -> u64 {
    let p = format!("{year}-");
    days.values().flat_map(|d| d.iter()).filter(|(k, _)| k.starts_with(&p)).map(|(_, s)| s).sum()
}

fn update(paths: &Paths, insts: &[Instance], days: &BTreeMap<String, Counts>, today: NaiveDate) -> Book {
    let p = book_path(paths);
    let mut book: Book = match std::fs::read(&p) {
        Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|e| {
            tracing::warn!("wrapped.json okunamadı, yeniden başlanıyor: {e}");
            let _ = std::fs::rename(&p, p.with_extension("json.bozuk"));
            Book::new()
        }),
        Err(_) => Book::new(),
    };
    let year = today.year();
    let now = totals(paths, insts);
    // Özellik yılbaşından hemen sonra geldiyse: eldeki sayaçlar geçen yılındır
    if today.month() == 1 && book.is_empty() && played_in(days, year - 1) > 0 {
        book.insert(year - 1, now.clone());
    }
    book.entry(year).or_default().raise(now);
    let tmp = p.with_extension("json.tmp");
    if let Err(e) = serde_json::to_vec(&book).map_err(std::io::Error::from).and_then(|b| std::fs::write(&tmp, b)).and_then(|_| std::fs::rename(&tmp, &p)) {
        tracing::warn!("wrapped.json yazılamadı: {e}");
    }
    book
}

/// Oturum bitince: sayaçların bu yılki son hâlini saklar
pub fn snapshot(paths: &Paths) {
    let insts = instances(paths);
    let days = day_table(paths, &insts, &crate::home::playlog(paths));
    update(paths, &insts, &days, Local::now().date_naive());
}

fn top(mut v: Vec<Named>, n: usize) -> Vec<Named> {
    v.retain(|x| x.count > 0);
    v.sort_by(|a, b| b.count.cmp(&a.count).then(a.id.cmp(&b.id)));
    v.truncate(n);
    v
}

pub fn build(paths: &Paths, year: Option<i32>, lang: &str) -> Wrapped {
    build_at(paths, year, lang, Local::now().date_naive())
}

fn build_at(paths: &Paths, year: Option<i32>, lang: &str, today: NaiveDate) -> Wrapped {
    let insts = instances(paths);
    let log = crate::home::playlog(paths);
    let table = day_table(paths, &insts, &log);
    let book = update(paths, &insts, &table, today);

    let mut years: BTreeSet<i32> = table.values().flat_map(|d| d.keys()).filter_map(|k| k.get(..4)?.parse().ok()).collect();
    years.insert(today.year());
    // Ocakta herkes biten yılı merak eder
    let year = year.unwrap_or_else(|| if today.month() == 1 && years.contains(&(today.year() - 1)) { today.year() - 1 } else { today.year() });
    let prefix = format!("{year}-");

    let empty = Totals::default();
    let end = book.get(&year).unwrap_or(&empty);
    let prev = book.range(..year).next_back().map(|(_, t)| t);
    let start = prev.unwrap_or(&empty);
    let gain = |a: &Counts, b: &Counts| -> Counts { a.iter().map(|(k, v)| (k.clone(), v.saturating_sub(b.get(k).copied().unwrap_or(0)))).filter(|(_, v)| *v > 0).collect() };

    let mut days = Counts::new();
    let mut packs = Counts::new();
    for (id, d) in &table {
        for (k, s) in d.iter().filter(|(k, _)| k.starts_with(&prefix)) {
            *days.entry(k.clone()).or_default() += s;
            *packs.entry(id.clone()).or_default() += s;
        }
    }
    // Eski sürümler oturumları 60 gün saklıyordu: paketin toplam sayacı daha fazlasını biliyorsa o alınır.
    // Önceki yılın kaydı yoksa yalnızca o yıl kurulan paketlerin toplamı kesin olarak o yılındır.
    let mut by_counter = gain(&end.packs, &start.packs);
    if prev.is_none() {
        by_counter.retain(|id, _| insts.iter().any(|i| &i.id == id && i.created.with_timezone(&Local).year() == year));
    }
    raise(&mut packs, by_counter);
    let total = packs.values().sum();

    let mut hours = vec![0u64; 24];
    let (mut sessions, mut longest) = (0, 0);
    for e in &log {
        let parts = spread(e.at, e.secs);
        if parts.first().map(|p| p.0.year()) == Some(year) {
            sessions += 1;
            longest = longest.max(e.secs);
        }
        for (d, h, s) in parts {
            if d.year() == year {
                hours[h] += s;
            }
        }
    }

    let names: HashMap<&str, &str> = end.names.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let packs = top(packs.into_iter().map(|(id, count)| Named { name: names.get(id.as_str()).map(|s| s.to_string()).unwrap_or_default(), id, count }).filter(|p| !p.name.is_empty()).collect(), 5);

    let mut servers = Counts::new();
    for (inst, s) in &end.servers {
        for (k, v) in gain(s, start.servers.get(inst).unwrap_or(&Counts::new())) {
            *servers.entry(k).or_default() += v;
        }
    }
    let mut places: Vec<Place> = gain(&end.worlds, &start.worlds)
        .into_iter()
        .map(|(k, secs)| Place { name: k.split_once('/').map(|x| x.1.to_string()).unwrap_or(k), secs, server: false })
        .chain(servers.into_iter().map(|(name, secs)| Place { name, secs, server: true }))
        .collect();
    places.sort_by(|a, b| b.secs.cmp(&a.secs).then(a.name.cmp(&b.name)));
    places.truncate(4);

    let mut sum = Counts::new();
    for (w, s) in &end.stats {
        for (k, v) in gain(s, start.stats.get(w).unwrap_or(&Counts::new())) {
            *sum.entry(k).or_default() += v;
        }
    }
    // Aynı kişinin çevrimdışı ve Microsoft kimliği farklıdır: adla birleştirilir, oyuncunun kendisi sayılmaz
    let player = end.people.get(&end.me).cloned().unwrap_or_default();
    let mut mates = Counts::new();
    for (k, v) in gain(&end.mates, &start.mates) {
        if let Some(n) = k.rsplit('/').next().and_then(|id| end.people.get(id)).filter(|n| **n != player) {
            *mates.entry(n.clone()).or_default() += v;
        }
    }
    let mut mates: Vec<Mate> = mates.into_iter().map(|(name, secs)| Mate { name, secs }).collect();
    mates.sort_by(|a, b| b.secs.cmp(&a.secs).then(a.name.cmp(&b.name)));
    mates.truncate(6);

    let dict = names_of(paths, lang);
    let group = |g: &str| -> Vec<Named> {
        sum.iter()
            .filter_map(|(k, v)| {
                let id = k.strip_prefix(g)?.strip_prefix(':')?;
                Some(Named { id: id.into(), name: label(&dict, id), count: *v })
            })
            .collect()
    };
    let one = |k: &str| sum.get(k).copied().unwrap_or(0);
    let stats = WorldStats {
        distance_cm: one("distance"),
        jumps: one("jump"),
        deaths: one("deaths"),
        kills: one("mob_kills"),
        crafted: one("crafted"),
        mined: sum.iter().filter(|(k, _)| k.starts_with("mined:")).map(|(_, v)| v).sum(),
        secs: one("ticks") / 20,
        mobs: top(group("killed"), 3),
        nemesis: top(group("killed_by"), 1).pop(),
    };

    Wrapped { year, player, mates, years: years.into_iter().rev().collect(), total, days, hours, sessions, longest, packs, places, stats, first: prev.is_none() }
}

// ───────── Canlı adları ─────────

/// Oyunun kendi çeviri dosyası (indirilmiş bir sürümden). İngilizcesi jar'ın içindedir; o zaman kimlikten üretilir.
fn names_of(paths: &Paths, lang: &str) -> HashMap<String, String> {
    let file = match lang {
        "tr" => "minecraft/lang/tr_tr.json",
        "de" => "minecraft/lang/de_de.json",
        _ => return HashMap::new(),
    };
    let mut idx: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(paths.assets().join("indexes"))
        .map(|rd| rd.flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect())
        .unwrap_or_default();
    idx.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, p) in idx {
        let Some(v) = read_json::<serde_json::Value>(&p) else { continue };
        let Some(hash) = v["objects"][file]["hash"].as_str() else { continue };
        let Some(dir) = hash.get(..2) else { continue };
        if let Some(m) = read_json(&paths.assets().join("objects").join(dir).join(hash)) {
            return m;
        }
    }
    HashMap::new()
}

fn label(dict: &HashMap<String, String>, id: &str) -> String {
    if let Some(n) = dict.get(&format!("entity.{}", id.replace(':', "."))) {
        return n.clone();
    }
    let s = id.rsplit(':').next().unwrap_or(id).replace('_', " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(y: i32, m: u32, d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, d).unwrap()
    }

    fn at(y: i32, m: u32, d: u32, h: u32) -> i64 {
        day(y, m, d).and_hms_opt(h, 0, 0).unwrap().and_local_timezone(Local).unwrap().timestamp()
    }

    fn setup(name: &str) -> Paths {
        let root = std::env::temp_dir().join(format!("west-wrapped-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("Ayarlar")).unwrap();
        let g = root.join("Paketler").join("Survival");
        std::fs::create_dir_all(g.join(".west")).unwrap();
        std::fs::write(
            g.join(".west/instance.json"),
            r#"{"id":"a","name":"Survival","icon":null,"group":null,"mcVersion":"26.2","loader":{"kind":"vanilla","version":null},"versionId":null,"javaPath":null,"memoryMb":null,"resolution":null,"created":"2025-03-01T12:00:00Z","lastPlayed":null,"totalPlaySecs":90000,"importedFrom":null}"#,
        )
        .unwrap();
        Paths::new(root)
    }

    fn world(p: &Paths, stone: u64, ticks: u64) {
        let d = p.instance_game_dir("a").join("saves/Ev/players/stats");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("ben.json"), format!(r#"{{"stats":{{"minecraft:mined":{{"minecraft:stone":{stone}}},"minecraft:killed":{{"minecraft:cave_spider":7}},"minecraft:custom":{{"minecraft:play_time":{ticks},"minecraft:walk_one_cm":500,"minecraft:fall_one_cm":9}}}}}}"#)).unwrap();
        std::fs::write(d.join("misafir.json"), r#"{"stats":{"minecraft:mined":{"minecraft:dirt":999},"minecraft:custom":{"minecraft:play_time":1}}}"#).unwrap();
    }

    fn log(p: &Paths, e: &[(i64, u64)]) {
        let v: Vec<_> = e.iter().map(|(at, secs)| serde_json::json!({"at": at, "secs": secs, "id": "a"})).collect();
        std::fs::write(p.config().join("playlog.json"), serde_json::to_vec(&v).unwrap()).unwrap();
    }

    #[test]
    fn sessions_split_at_hours_and_midnight() {
        let v = spread(at(2027, 1, 1, 1), 2 * 3600);
        assert_eq!(v, vec![(day(2026, 12, 31), 23, 3600), (day(2027, 1, 1), 0, 3600)]);
        assert!(spread(0, 0).is_empty());
    }

    #[test]
    fn each_year_counts_only_itself() {
        let p = setup("years");
        world(&p, 100, 2000);
        log(&p, &[(at(2026, 12, 30, 20), 3600)]);
        let a = build_at(&p, None, "en", day(2026, 12, 31));
        assert_eq!((a.year, a.total, a.stats.mined, a.first), (2026, 3600, 100, true));
        assert_eq!((a.stats.mobs[0].name.as_str(), a.stats.distance_cm), ("Cave spider", 500));

        // Yeni yıl: 40 taş daha
        world(&p, 140, 3000);
        log(&p, &[(at(2026, 12, 30, 20), 3600), (at(2027, 2, 3, 20), 7200)]);
        let b = build_at(&p, None, "en", day(2027, 2, 4));
        assert_eq!((b.year, b.total, b.stats.mined, b.first), (2027, 7200, 40, false));
        assert_eq!(b.years, vec![2027, 2026]);
        // Geçen yılın özeti değişmez; dünya silinse de sayılar durur
        std::fs::remove_dir_all(p.instance_game_dir("a").join("saves")).unwrap();
        assert_eq!(build_at(&p, Some(2026), "en", day(2027, 2, 4)).stats.mined, 100);
        assert_eq!(build_at(&p, None, "en", day(2027, 2, 4)).stats.mined, 40);
        let _ = std::fs::remove_dir_all(&p.root);
    }

    #[test]
    fn january_opens_the_finished_year() {
        let p = setup("january");
        world(&p, 100, 2000);
        log(&p, &[(at(2026, 12, 30, 20), 3600)]);
        let w = build_at(&p, None, "en", day(2027, 1, 2));
        assert_eq!((w.year, w.total, w.stats.mined), (2026, 3600, 100));
        assert_eq!(build_at(&p, Some(2027), "en", day(2027, 1, 2)).stats.mined, 0);
        let _ = std::fs::remove_dir_all(&p.root);
    }

    #[test]
    fn same_day_is_not_counted_twice() {
        let p = setup("twice");
        log(&p, &[(at(2026, 12, 30, 20), 3600)]);
        let c = p.instance_game_dir("a").join("config");
        std::fs::create_dir_all(&c).unwrap();
        std::fs::write(c.join("west-stats.json"), r#"{"days":{"2026-12-30":3000,"2026-05-01":600},"worlds":{"Ev":3000},"servers":{"mc.ornek.net":600}}"#).unwrap();
        let w = build_at(&p, None, "en", day(2026, 12, 31));
        assert_eq!((w.total, w.days.len()), (4200, 2));
        assert_eq!((w.places[0].name.as_str(), w.places[1].server), ("Ev", true));
        let _ = std::fs::remove_dir_all(&p.root);
    }

    #[test]
    fn people_get_their_real_names() {
        let p = setup("names");
        log(&p, &[(at(2026, 12, 30, 20), 3600)]);
        let g = p.instance_game_dir("a");
        let d = g.join("saves/Ev/stats");
        std::fs::create_dir_all(&d).unwrap();
        for (who, ticks) in [("AA-1", 90_000), ("bb-2", 40_000), ("cc-3", 20_000), ("dd-4", 10_000), ("ee-5", 5_000)] {
            std::fs::write(d.join(format!("{who}.json")), format!(r#"{{"stats":{{"minecraft:custom":{{"minecraft:play_time":{ticks}}}}}}}"#)).unwrap();
        }
        // cc-3: oyuncunun kendi çevrimdışı kimliği; ee-5: adı bilinmiyor
        std::fs::write(g.join("usercache.json"), r#"[{"name":"Deniz","uuid":"aa-1"},{"name":"Mert","uuid":"bb-2"},{"name":"Deniz","uuid":"cc-3"},{"name":"Ece","uuid":"dd-4"}]"#).unwrap();
        let w = build_at(&p, None, "tr", day(2026, 12, 31));
        assert_eq!(w.player, "Deniz");
        assert_eq!(w.mates.iter().map(|m| (m.name.as_str(), m.secs)).collect::<Vec<_>>(), [("Mert", 2000), ("Ece", 500)]);
        // Oyun adları unutsa da özet bilir
        std::fs::remove_file(g.join("usercache.json")).unwrap();
        assert_eq!(build_at(&p, None, "tr", day(2026, 12, 31)).mates.len(), 2);
        let _ = std::fs::remove_dir_all(&p.root);
    }

    #[test]
    fn empty_install_does_not_fail() {
        let p = Paths::new(std::env::temp_dir().join(format!("west-wrapped-yok-{}", std::process::id())));
        assert_eq!(build_at(&p, None, "tr", day(2026, 12, 31)).total, 0);
    }
}
