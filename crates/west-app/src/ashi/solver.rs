//! Ashi Çözücü (`AshiSolver.tsx` portu): çökme raporunu okur, suçlu modu ve nedeni açıklar; modu düzeltir, kapatır
//! ya da suçlu avına yönlendirir.

use super::poses::Mood;
use super::{hunt, lines, set_avatar_mood, svc};
use crate::i18n::{tr, trf};
use crate::{App, DetailState, SolverState};
use slint::ComponentHandle;
use std::cell::RefCell;
use west_core::crash::analyze::{Analysis, Cause};
use west_core::crash::fixer::FixReport;

struct S {
    id: String,
    name: String,
    mod_count: usize,
    a: Option<Analysis>,
    fixed: Option<FixReport>,
    done: String,
    error: String,
}

thread_local! {
    static SOLVER: RefCell<Option<S>> = const { RefCell::new(None) };
}

const ISSUES_URL: &str = "https://github.com/ashistan5200-png/West-Launcher/issues";

/// Rapordan anlamlı bir şey çıktı mı (suçlu ya da bilinen neden)
pub fn useful(a: &Option<Analysis>) -> bool {
    a.as_ref().map(|a| a.culprit.is_some() || a.cause != Cause::Unknown).unwrap_or(false)
}

/// Çözümleme sonucu geldi: pencereyi aç (otomatikse ve işe yaramazsa suçlu avı öner)
pub fn on_analysis(app: &App, id: String, name: String, mod_count: usize, auto: bool, res: Result<Option<Analysis>, String>) {
    let a = res.ok().flatten();
    if auto && !useful(&a) {
        if mod_count >= 2 {
            hunt::show_offer(app, id, name, mod_count);
        }
        return;
    }
    if hunt::running(&id) {
        return;
    }
    SOLVER.with(|s| *s.borrow_mut() = Some(S { id, name, mod_count, a, fixed: None, done: String::new(), error: String::new() }));
    app.global::<SolverState>().set_view(0);
    app.global::<SolverState>().set_details_open(false);
    app.global::<SolverState>().set_busy(false);
    set_avatar_mood(Mood::Idle);
    fill(app);
    app.global::<SolverState>().set_open(true);
}

fn fill(app: &App) {
    let st = app.global::<SolverState>();
    SOLVER.with(|s| {
        let s = s.borrow();
        let Some(s) = s.as_ref() else { return };
        let a = s.a.as_ref();
        let c = a.and_then(|a| a.culprit.as_ref());
        st.set_name(s.name.clone().into());
        st.set_line(lines::solver_line(a.is_some(), c.map(|c| (c.name.as_str(), c.ours))).into());
        st.set_has_analysis(a.is_some());
        let (t, w, f) = lines::cause_text(a.map(|a| &a.cause).unwrap_or(&Cause::Unknown));
        st.set_cause_title(t.into());
        st.set_cause_why(w.into());
        st.set_cause_fix(f.into());
        st.set_detail(a.and_then(|a| a.detail.clone()).unwrap_or_default().into());
        let tech: Vec<String> = a
            .map(|a| {
                [
                    a.description.as_ref().map(|d| format!("Description: {d}")),
                    a.exception.clone(),
                    a.frame.as_ref().map(|f| format!("→ {f}")),
                    Some(format!("({})", a.source)),
                ]
                .into_iter()
                .flatten()
                .collect()
            })
            .unwrap_or_default();
        st.set_tech(if a.map(|a| a.exception.is_some() || a.frame.is_some()).unwrap_or(false) { tech.join("\n").into() } else { "".into() });
        st.set_has_culprit(c.is_some());
        st.set_culprit_name(c.map(|c| c.name.clone()).unwrap_or_default().into());
        st.set_culprit_file(c.map(|c| format!("{}{}", c.file, if c.library { format!(" · {}", tr("kütüphane")) } else { String::new() })).unwrap_or_default().into());
        st.set_culprit_tag(lines::via_tag(a.and_then(|a| a.via.as_deref())).into());
        let ours = c.map(|c| c.ours).unwrap_or(false);
        let lib = c.map(|c| c.library).unwrap_or(false);
        let cause = a.map(|a| &a.cause);
        st.set_library(lib);
        st.set_ours(ours);
        st.set_can_fix(c.is_some() && !ours && cause == Some(&Cause::BadResourcePath));
        st.set_can_disable(c.is_some() && !ours && !lib);
        st.set_can_update(c.is_some() && !ours);
        st.set_can_memory(cause == Some(&Cause::OutOfMemory));
        st.set_can_content(matches!(cause, Some(Cause::MissingDependency) | Some(Cause::MissingClass)));
        st.set_can_hunt(c.is_none() && s.mod_count >= 2);
        match &s.fixed {
            Some(f) => {
                st.set_fixed(true);
                st.set_fixed_text(trf("{0} dosya adı, {1} kod dosyası ve {2} ayar dosyası düzeltildi. Oyunu yeniden başlatıp dene.", &[&f.renamed, &f.patched_classes, &f.patched_files]).into());
                let ex: Vec<String> = f
                    .examples
                    .iter()
                    .take(4)
                    .map(|(x, y)| format!("{} → {}", x.rsplit('/').next().unwrap_or(x), y.rsplit('/').next().unwrap_or(y)))
                    .collect();
                st.set_fixed_examples(ex.join("\n").into());
            }
            None => {
                st.set_fixed(false);
                st.set_fixed_examples("".into());
            }
        }
        st.set_done(s.done.clone().into());
        st.set_error(s.error.clone().into());
    });
}

pub fn close(app: &App) {
    app.global::<SolverState>().set_open(false);
    SOLVER.with(|s| *s.borrow_mut() = None);
}

pub fn on_fixed(app: &App, res: Result<FixReport, String>) {
    app.global::<SolverState>().set_busy(false);
    SOLVER.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            match res {
                Ok(f) => {
                    s.fixed = Some(f);
                    s.error.clear();
                }
                Err(e) => s.error = e,
            }
        }
    });
    fill(app);
    set_avatar_mood(Mood::Celebrate);
}

pub fn on_undone(app: &App, res: Result<(), String>) {
    SOLVER.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            match res {
                Ok(()) => {
                    s.fixed = None;
                    s.done = tr("Geri aldım; mod eski haline döndü.");
                }
                Err(e) => s.error = e,
            }
        }
    });
    fill(app);
}

pub fn on_disabled(app: &App, res: Result<Vec<String>, String>) {
    SOLVER.with(|s| {
        if let Some(s) = s.borrow_mut().as_mut() {
            match res {
                Ok(_) => {
                    let n = s.a.as_ref().and_then(|a| a.culprit.as_ref()).map(|c| c.name.clone()).unwrap_or_default();
                    s.done = trf("{0} kapatıldı. Oyunu yeniden başlatabilirsin; istediğin zaman İçerik sekmesinden geri açarsın.", &[&n]);
                    s.error.clear();
                }
                Err(e) => s.error = e,
            }
        }
    });
    fill(app);
}

/// Ayrıntı sayfasını aç ve sekmeyi seç
fn go_detail(app: &App, id: &str, tab: &str) {
    app.invoke_open_instance(id.into());
    let st = app.global::<DetailState>();
    st.set_tab(tab.into());
    st.invoke_tab_changed(tab.into());
}

pub fn wire(app: &App) {
    let weak = app.as_weak();
    app.global::<SolverState>().on_act(move |k| {
        let Some(a) = weak.upgrade() else { return };
        let (id, name, mod_count) = SOLVER.with(|s| s.borrow().as_ref().map(|s| (s.id.clone(), s.name.clone(), s.mod_count)).unwrap_or_default());
        let st = a.global::<SolverState>();
        match k.as_str() {
            "close" => close(&a),
            "details" => st.set_details_open(!st.get_details_open()),
            "back" => {
                // av onayından çözüme dön (çözüm yoksa kapat)
                if SOLVER.with(|s| s.borrow().is_some()) {
                    st.set_view(0);
                    set_avatar_mood(Mood::Idle);
                } else {
                    close(&a);
                }
            }
            "fix" => {
                let (file, detail) = SOLVER.with(|s| {
                    s.borrow().as_ref().and_then(|s| s.a.as_ref()).map(|a| (a.culprit.as_ref().map(|c| c.file.clone()), a.detail.clone())).unwrap_or_default()
                });
                if let (Some(file), Some(sv)) = (file, svc()) {
                    st.set_busy(true);
                    sv.fix_mod(id, file, detail);
                }
            }
            "undo" => {
                let f = SOLVER.with(|s| s.borrow().as_ref().and_then(|s| s.fixed.as_ref().map(|f| (f.file.clone(), f.backup.clone()))));
                if let (Some((file, backup)), Some(sv)) = (f, svc()) {
                    sv.undo_fix(id, file, backup);
                }
            }
            "disable" => {
                let file = SOLVER.with(|s| s.borrow().as_ref().and_then(|s| s.a.as_ref()).and_then(|a| a.culprit.as_ref().map(|c| c.file.clone())));
                if let (Some(file), Some(sv)) = (file, svc()) {
                    sv.disable_mods(id, vec![file], false);
                }
            }
            "update" | "content" => {
                close(&a);
                go_detail(&a, &id, "content");
            }
            "memory" => {
                close(&a);
                go_detail(&a, &id, "settings");
            }
            "report" => crate::platform::open_url(ISSUES_URL),
            "play" => {
                close(&a);
                if let Some(sv) = svc() {
                    sv.launch(id, None);
                }
            }
            "hunt" => {
                if let Some(sv) = svc() {
                    sv.plan_hunt(id, name, mod_count);
                }
            }
            "start" => hunt::start(&a),
            _ => {}
        }
    });
}

/// Ekran görüntüsü örnekleri
pub fn shot(app: &App, overlay: &str) {
    let (cause, culprit, detail, exception) = match overlay {
        "solver-oom" => (Cause::OutOfMemory, None, None, Some("java.lang.OutOfMemoryError: Java heap space".to_string())),
        _ => (
            Cause::BadResourcePath,
            Some(west_core::crash::analyze::Culprit { file: "Ornek-Mod-1.4.2.jar".into(), name: "Örnek Mod".into(), ids: vec!["ornekmod".into()], ours: false, library: false }),
            Some("assets/ornekmod/textures/blok/Çiçek.png".to_string()),
            Some("net.minecraft.ResourceLocationException: Non [a-z0-9/._-] character in path".to_string()),
        ),
    };
    let a = Analysis {
        source: "crash-reports/crash-2026-12-15_12.00.00-client.txt".into(),
        cause: cause.clone(),
        detail,
        description: Some("Initializing game".into()),
        exception,
        culprit,
        frame: Some("com.ornek.mod.Yukleyici.yukle(Yukleyici.java:42)".into()),
        via: Some("stack".into()),
    };
    let name = "Mavi Vadi Survival".to_string();
    SOLVER.with(|s| *s.borrow_mut() = Some(S { id: "demo".into(), name: name.clone(), mod_count: 24, a: Some(a), fixed: None, done: String::new(), error: String::new() }));
    app.global::<SolverState>().set_view(0);
    if overlay == "solver-fixed" {
        SOLVER.with(|s| {
            if let Some(s) = s.borrow_mut().as_mut() {
                s.fixed = Some(FixReport {
                    file: "Ornek-Mod-1.4.2.jar".into(),
                    backup: "Ornek-Mod-1.4.2.jar.west-backup".into(),
                    renamed: 3,
                    patched_classes: 2,
                    patched_files: 1,
                    examples: vec![("assets/ornekmod/textures/blok/Çiçek.png".into(), "assets/ornekmod/textures/blok/cicek.png".into())],
                });
            }
        });
    }
    fill(app);
    if overlay == "solver-confirm" {
        hunt::shot_confirm(app, &name);
    }
    app.global::<SolverState>().set_open(true);
    let _ = cause;
}
