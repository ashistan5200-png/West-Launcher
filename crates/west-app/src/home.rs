//! Ana sayfa: selamlama, kaldığın dünyalar, kayıtlı sunucular, haftalık oyun süresi

use slint::ComponentHandle as _;
use crate::{App, HomeRow, Services};
use chrono::{Datelike, Local, Timelike};
use slint::{ModelRc, VecModel};
use west_core::paths::Paths;

fn row(title: &str, sub: &str, key: &str) -> HomeRow {
    let hue = (crate::data::hash(title) % 360) as f32;
    HomeRow {
        title: title.into(),
        sub: sub.into(),
        letter: title.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default().into(),
        color: crate::data::hsl(hue, 0.5, 0.42),
        key: key.into(),
    }
}

pub fn greeting() -> (String, String) {
    let now = Local::now();
    let g = match now.hour() {
        5..=11 => "Günaydın",
        12..=17 => "İyi günler",
        18..=22 => "İyi akşamlar",
        _ => "İyi geceler",
    };
    const GUN: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
    const AY: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
    let eyebrow = format!("{} {} {}", now.day(), AY[now.month0() as usize], GUN[now.weekday().num_days_from_monday() as usize]).to_uppercase();
    (g.to_string(), eyebrow)
}

pub fn apply(app: &App, s: west_core::home::HomeSummary) {
    let ago = |ts: i64| crate::data::relative(Some(chrono::DateTime::from_timestamp(ts, 0).unwrap_or_default()));
    let worlds: Vec<HomeRow> = s.worlds.iter().take(4).map(|w| row(&w.folder, &format!("{} · {}", w.instance_name, ago(w.last_played)), &w.instance_id)).collect();
    let servers: Vec<HomeRow> = s.servers.iter().take(4).map(|v| row(&v.name, &format!("{} · {}", v.instance_name, v.address), &v.address)).collect();
    app.set_home_worlds(ModelRc::new(VecModel::from(worlds)));
    app.set_home_servers(ModelRc::new(VecModel::from(servers)));
    let max = s.week.days.iter().copied().max().unwrap_or(0).max(1) as f32;
    let bars: Vec<f32> = s.week.days.iter().map(|d| *d as f32 / max).collect();
    app.set_home_week(ModelRc::new(VecModel::from(bars)));
    app.set_home_week_total(if s.week.total == 0 { "Bu hafta henüz oynamadın".into() } else { format!("{} oynadın", crate::data::duration(s.week.total)).into() });
    app.set_home_week_top(s.week.top_instance.unwrap_or_default().into());
    app.set_home_loaded(true);
}

pub fn demo(app: &App) {
    let now = chrono::Utc::now().timestamp();
    let s = west_core::home::HomeSummary {
        worlds: vec![
            west_core::home::RecentWorld { instance_id: "a".into(), instance_name: "Survival 26.2".into(), folder: "Yeni Dünya".into(), last_played: now - 3600, icon: None },
            west_core::home::RecentWorld { instance_id: "a".into(), instance_name: "Survival 26.2".into(), folder: "Köy Projesi".into(), last_played: now - 86400 * 2, icon: None },
        ],
        servers: vec![west_core::home::SavedServer { instance_id: "a".into(), instance_name: "Survival 26.2".into(), name: "Hypixel".into(), address: "mc.hypixel.net".into(), icon: None }],
        week: west_core::home::WeekPlay { days: vec![1200, 0, 5400, 3600, 0, 9000, 2400], total: 21600, top_instance: Some("Survival 26.2".into()) },
    };
    apply(app, s);
}

pub fn load(app: slint::Weak<App>) {
    std::thread::spawn(move || {
        let s = west_core::home::summary(&Paths::new(Paths::default_root()));
        let _ = app.upgrade_in_event_loop(move |a| apply(&a, s));
    });
}

pub fn wire(app: &App, svc: Option<Services>) {
    let (g, e) = greeting();
    app.set_greeting(slint::SharedString::from(g));
    app.set_home_eyebrow(slint::SharedString::from(e));
    match svc {
        Some(h) => {
            load(app.as_weak());
            app.on_play(move |id| h.play(id.to_string()));
        }
        None => app.on_play(|id| println!("oyna: {id}")),
    }
}

pub fn shot(_app: &App, _overlay: &str) {}
