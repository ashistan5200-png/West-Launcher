//! Otomatik Suçlu Avcısı arayüzü (`AshiConfirmModal.tsx`, `AshiDock.tsx`): öneri kartı, onay penceresi,
//! av sürerken ilerleme kartı ve sonuç. Avın kendisi `west_core::commands::ashi`'dedir; olaylar `on_event`'e gelir.

use super::poses::Mood;
use super::{lines, set_avatar_mood, solver, svc};
use crate::i18n::{tr, trf};
use crate::{App, AshiState, SolverState};
use slint::{ComponentHandle, ModelRc, Timer, VecModel};
use std::cell::{Cell, RefCell};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Status {
    Running,
    Done,
    Cancelled,
    Error,
}

struct View {
    id: String,
    status: Status,
    round: u32,
    max_rounds: u32,
    suspects: usize,
    total: usize,
    title: String,
    line: String,
    reaction: String,
    note: String,
    /// Sonuçtaki modlar: (dosya, ad)
    mods: Vec<(String, String)>,
    can_disable: bool,
}

struct Offer {
    id: String,
    name: String,
    mod_count: usize,
}

struct Confirm {
    id: String,
    name: String,
}

thread_local! {
    static VIEW: RefCell<Option<View>> = const { RefCell::new(None) };
    static OFFER: RefCell<Option<Offer>> = const { RefCell::new(None) };
    static CONFIRM: RefCell<Option<Confirm>> = const { RefCell::new(None) };
    static SEED: Cell<usize> = const { Cell::new(1) };
    static REACT: RefCell<Option<Timer>> = const { RefCell::new(None) };
}

fn seed() -> usize {
    SEED.with(|s| {
        let v = s.get().wrapping_mul(1103515245).wrapping_add(12345) & 0x7fffffff;
        s.set(v);
        v >> 4
    })
}

/// Av süren paketin kimliği (her iş parçacığından okunabilir; Oyna düğmesi av sürerken kilitlenir)
static HUNTING: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

pub fn hunting(id: &str) -> bool {
    HUNTING.lock().map(|h| h.as_deref() == Some(id)).unwrap_or(false)
}

fn lock_sync() {
    let id = VIEW.with(|v| v.borrow().as_ref().filter(|v| v.status == Status::Running).map(|v| v.id.clone()));
    if let Ok(mut h) = HUNTING.lock() {
        *h = id;
    }
}

/// Bu örnekte av sürüyor mu
pub fn running(id: &str) -> bool {
    VIEW.with(|v| v.borrow().as_ref().map(|v| v.id == id && v.status == Status::Running).unwrap_or(false))
}

fn clear_card(app: &App) {
    lock_sync();
    app.global::<AshiState>().set_card(0);
}

fn push(app: &App) {
    lock_sync();
    let st = app.global::<AshiState>();
    VIEW.with(|v| {
        let v = v.borrow();
        let Some(v) = v.as_ref() else { return };
        st.set_card(match v.status {
            Status::Running => 2,
            _ => 3,
        });
        st.set_card_title(v.title.clone().into());
        st.set_card_line(v.line.clone().into());
        st.set_card_reaction(v.reaction.clone().into());
        st.set_card_note(v.note.clone().into());
        st.set_card_error(v.status == Status::Error);
        st.set_card_progress(trf("Tur {0}/{1} · {2} şüpheli mod", &[&v.round, &v.max_rounds, &v.suspects]).into());
        st.set_card_fraction(if v.max_rounds == 0 { 0.0 } else { (v.round as f32 / v.max_rounds as f32).clamp(0.0, 1.0) });
        let mods: Vec<slint::SharedString> = if v.can_disable || v.status == Status::Done { v.mods.iter().map(|m| m.1.clone().into()).collect() } else { vec![] };
        st.set_card_mods(ModelRc::new(VecModel::from(mods)));
    });
}

/// Çökmeden sonra: rapordan suçlu çıkmadıysa Ashi suçlu avı önerir
pub fn show_offer(app: &App, id: String, name: String, mod_count: usize) {
    if running(&id) {
        return;
    }
    let line = lines::offer(&name, seed());
    OFFER.with(|o| *o.borrow_mut() = Some(Offer { id, name, mod_count }));
    {
            VIEW.with(|v| *v.borrow_mut() = None);
            lock_sync();
        }
    let st = app.global::<AshiState>();
    st.set_card(1);
    st.set_card_title(tr("Suçlu Avcısı").into());
    st.set_card_line(line.into());
    st.set_card_reaction("".into());
    st.set_card_note(tr("Otomatik Suçlu Avcısı'nı çalıştırmak istiyor musun?").into());
    st.set_card_error(false);
    st.set_card_mods(ModelRc::new(VecModel::from(Vec::<slint::SharedString>::new())));
    set_avatar_mood(Mood::Wave);
}

/// Av planı geldi: onay penceresini aç
pub fn on_plan(app: &App, id: String, name: String, res: Result<west_core::commands::ashi::HuntPlan, String>) {
    let st = app.global::<SolverState>();
    match res {
        Ok(p) => {
            CONFIRM.with(|c| *c.borrow_mut() = Some(Confirm { id, name: name.clone() }));
            fill_confirm(app, &name, p.mod_count, p.max_rounds);
            clear_card_if_offer(app);
            st.set_open(true);
        }
        Err(e) => {
            crate::ui_util::toast(app, "error", &e);
        }
    }
}

fn clear_card_if_offer(app: &App) {
    if app.global::<AshiState>().get_card() == 1 {
        clear_card(app);
    }
}

fn fill_confirm(app: &App, name: &str, mods: usize, rounds: u32) {
    let st = app.global::<SolverState>();
    st.set_view(1);
    st.set_conf_text(trf("{0} içindeki {1} modu ikiye bölerek tarayacağım. Her turda oyunu açıp ana menüye ulaşıp ulaşmadığına bakacağım.", &[&name, &mods]).into());
    st.set_conf_rounds(trf("En fazla ~{0} tur · tahminen", &[&rounds]).into());
    st.set_conf_time(trf("{0}–{1} dakika", &[&rounds, &(rounds * 3)]).into());
    st.set_conf_error("".into());
    st.set_conf_busy(false);
    st.set_busy(false);
    set_avatar_mood(Mood::Think);
}

/// "Avı başlat"
pub fn start(app: &App) {
    let Some(id) = CONFIRM.with(|c| c.borrow().as_ref().map(|c| c.id.clone())) else { return };
    let st = app.global::<SolverState>();
    st.set_conf_busy(true);
    st.set_conf_error("".into());
    if let Some(s) = svc() {
        s.start_hunt(id);
    }
}

pub fn on_started(app: &App, id: String, res: Result<west_core::commands::ashi::HuntPlan, String>) {
    let st = app.global::<SolverState>();
    st.set_conf_busy(false);
    match res {
        Ok(p) => {
            let name = CONFIRM.with(|c| c.borrow().as_ref().map(|c| c.name.clone())).unwrap_or_default();
            CONFIRM.with(|c| *c.borrow_mut() = None);
            solver::close(app);
            OFFER.with(|o| *o.borrow_mut() = None);
            VIEW.with(|v| {
                *v.borrow_mut() = Some(View {
                    id,
                    status: Status::Running,
                    round: 0,
                    max_rounds: p.max_rounds,
                    suspects: p.mod_count,
                    total: p.mod_count,
                    title: if name.is_empty() { tr("Suçlu Avcısı") } else { name },
                    line: lines::baseline(seed()),
                    reaction: String::new(),
                    note: String::new(),
                    mods: vec![],
                    can_disable: false,
                })
            });
            set_avatar_mood(Mood::Search);
            push(app);
        }
        Err(e) => st.set_conf_error(e.into()),
    }
}

fn names(v: &serde_json::Value) -> Vec<(String, String)> {
    v.as_array()
        .map(|a| a.iter().map(|m| (m["file"].as_str().unwrap_or("").to_string(), m["name"].as_str().unwrap_or("").to_string())).collect())
        .unwrap_or_default()
}

fn react_back(app: &App) {
    let weak = app.as_weak();
    let t = Timer::default();
    t.start(slint::TimerMode::SingleShot, Duration::from_millis(2500), move || {
        if weak.upgrade().is_some() && VIEW.with(|v| v.borrow().as_ref().map(|v| v.status == Status::Running).unwrap_or(false)) {
            set_avatar_mood(Mood::Search);
        }
    });
    REACT.with(|r| *r.borrow_mut() = Some(t));
}

/// `ashi` olayı: started | testing | tested | done | cancelled | error
pub fn on_event(app: &App, p: serde_json::Value) {
    let id = p["instanceId"].as_str().unwrap_or_default().to_string();
    let kind = p["kind"].as_str().unwrap_or_default().to_string();
    if id.is_empty() {
        return;
    }
    let known = VIEW.with(|v| v.borrow().as_ref().map(|v| v.id == id).unwrap_or(false));
    if !known && kind != "started" {
        return;
    }
    let max = p["maxRounds"].as_u64().unwrap_or(0) as u32;
    let total = p["totalMods"].as_u64().unwrap_or(0) as usize;
    let round = p["round"].as_u64().unwrap_or(0) as u32;
    let suspects = p["suspects"].as_u64().unwrap_or(0) as usize;
    let phase = p["phase"].as_str().unwrap_or("").to_string();
    if !known {
        let name = CONFIRM.with(|c| c.borrow().as_ref().map(|c| c.name.clone())).or_else(|| OFFER.with(|o| o.borrow().as_ref().map(|o| o.name.clone()))).unwrap_or_default();
        VIEW.with(|v| {
            *v.borrow_mut() = Some(View {
                id: id.clone(),
                status: Status::Running,
                round: 0,
                max_rounds: max,
                suspects: total,
                total,
                title: if name.is_empty() { tr("Suçlu Avcısı") } else { name },
                line: lines::baseline(seed()),
                reaction: String::new(),
                note: String::new(),
                mods: vec![],
                can_disable: false,
            })
        });
        set_avatar_mood(Mood::Search);
    }
    let mut mood: Option<Mood> = None;
    let mut react = false;
    VIEW.with(|v| {
        let mut v = v.borrow_mut();
        let Some(v) = v.as_mut() else { return };
        v.round = round;
        if max > 0 {
            v.max_rounds = max;
        }
        v.suspects = suspects;
        if total > 0 {
            v.total = total;
        }
        match kind.as_str() {
            "testing" => {
                v.reaction.clear();
                v.line = match phase.as_str() {
                    "baseline" => lines::baseline(seed()),
                    "verify" => lines::verify(seed()),
                    _ => lines::testing(seed()),
                };
                mood = Some(Mood::Search);
            }
            "tested" => {
                let outcome = p["outcome"].as_str().unwrap_or("");
                v.reaction = p["message"].as_str().map(str::to_string).unwrap_or_else(|| match outcome {
                    "crash" => lines::crashed(seed()),
                    "other" => lines::other(seed()),
                    _ => lines::survived(seed()),
                });
                mood = Some(match outcome {
                    "crash" => Mood::Bonk,
                    "other" => Mood::Think,
                    _ => Mood::Wave,
                });
                react = true;
            }
            "done" => {
                v.status = Status::Done;
                v.reaction.clear();
                let verdict = &p["verdict"];
                let vk = verdict["kind"].as_str().unwrap_or("");
                v.title = tr("Suçlu Avcısı");
                v.note.clear();
                v.mods.clear();
                match vk {
                    "culprit" => {
                        let ms = names(&verdict["mods"]);
                        let all_lib = verdict["mods"].as_array().map(|a| !a.is_empty() && a.iter().all(|m| m["library"].as_bool().unwrap_or(false))).unwrap_or(false);
                        v.line = if all_lib { lines::library_culprit() } else { lines::culprit(ms.len()) };
                        v.can_disable = !all_lib;
                        v.mods = ms;
                        mood = Some(Mood::Celebrate);
                    }
                    "combination" => {
                        v.line = lines::combination();
                        v.mods = names(&verdict["suspects"]);
                        v.can_disable = false;
                        mood = Some(Mood::Think);
                    }
                    "dependency" => {
                        v.line = lines::dependency();
                        v.note = verdict["message"].as_str().unwrap_or("").to_string();
                        mood = Some(Mood::Think);
                    }
                    _ => {
                        v.line = lines::not_reproduced();
                        mood = Some(Mood::Sad);
                    }
                }
            }
            "cancelled" => {
                v.status = Status::Cancelled;
                v.line = lines::cancelled();
                v.reaction.clear();
                mood = Some(Mood::Wave);
            }
            "error" => {
                v.status = Status::Error;
                v.line = lines::error();
                v.note = p["message"].as_str().unwrap_or("").to_string();
                mood = Some(Mood::Sad);
            }
            _ => {}
        }
    });
    if let Some(m) = mood {
        set_avatar_mood(m);
    }
    if react {
        react_back(app);
    }
    push(app);
    // bitti/iptal/hata: modlar eski haline döndü, listeyi tazele
    if matches!(kind.as_str(), "done" | "cancelled" | "error") {
        crate::reload(app);
    }
}

pub fn wire(app: &App) {
    let weak = app.as_weak();
    app.global::<AshiState>().on_card_act(move |k| {
        let Some(a) = weak.upgrade() else { return };
        match k.as_str() {
            "run" => {
                if let (Some((id, name, n)), Some(s)) = (OFFER.with(|o| o.borrow().as_ref().map(|o| (o.id.clone(), o.name.clone(), o.mod_count))), svc()) {
                    s.plan_hunt(id, name, n);
                }
            }
            "dismiss" => {
                OFFER.with(|o| *o.borrow_mut() = None);
                clear_card(&a);
            }
            "cancel" => {
                if let (Some(id), Some(s)) = (VIEW.with(|v| v.borrow().as_ref().map(|v| v.id.clone())), svc()) {
                    s.cancel_hunt(id);
                }
            }
            "disable" => {
                if let Some((id, files)) = VIEW.with(|v| v.borrow().as_ref().map(|v| (v.id.clone(), v.mods.iter().map(|m| m.0.clone()).collect::<Vec<_>>()))) {
                    if let Some(s) = svc() {
                        s.disable_mods(id, files, true);
                    }
                }
            }
            _ => {
                // close: süren av kartı kapatılırsa av sürer; yalnızca biten kart kapanır
                let running = VIEW.with(|v| v.borrow().as_ref().map(|v| v.status == Status::Running).unwrap_or(false));
                if !running {
                    {
            VIEW.with(|v| *v.borrow_mut() = None);
            lock_sync();
        }
                    OFFER.with(|o| *o.borrow_mut() = None);
                    clear_card(&a);
                }
            }
        }
    });
}

/// Modlar kapatıldı (av sonucu kartından)
pub fn on_disabled(app: &App, res: Result<Vec<String>, String>) {
    match res {
        Ok(f) => {
            crate::ui_util::toast(app, "ok", &trf("{0} mod kapatıldı. İstediğin zaman İçerik sekmesinden geri açarsın.", &[&f.len()]));
            {
            VIEW.with(|v| *v.borrow_mut() = None);
            lock_sync();
        }
            clear_card(app);
            crate::reload(app);
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

// ───────── ekran görüntüsü ─────────
pub fn shot_confirm(app: &App, name: &str) {
    CONFIRM.with(|c| *c.borrow_mut() = Some(Confirm { id: "demo".into(), name: name.to_string() }));
    fill_confirm(app, name, 24, 5);
    app.global::<SolverState>().set_view(1);
}

pub fn shot(app: &App, overlay: &str) {
    match overlay {
        "ashi-offer" => show_offer(app, "demo".into(), "Mavi Vadi Survival".into(), 24),
        "ashi-hunt" | "ashi-done" => {
            let done = overlay == "ashi-done";
            VIEW.with(|v| {
                *v.borrow_mut() = Some(View {
                    id: "demo".into(),
                    status: if done { Status::Done } else { Status::Running },
                    round: 3,
                    max_rounds: 5,
                    suspects: 6,
                    total: 24,
                    title: "Mavi Vadi Survival".into(),
                    line: if done { lines::culprit(1) } else { lines::testing(1) },
                    reaction: if done { String::new() } else { lines::crashed(0) },
                    note: String::new(),
                    mods: if done { vec![("ornek.jar".into(), "Örnek Mod".into())] } else { vec![] },
                    can_disable: done,
                })
            });
            set_avatar_mood(if done { Mood::Celebrate } else { Mood::Search });
            push(app);
        }
        _ => {}
    }
}
