//! Takılma Bulucu: FPS düşüşlerinin nedenini bulur (Hata Bulucu gibi, ama kilitlenme değil takılma için).
//! Yalnızca eldeki kayıtlara bakar: son oturum ölçümleri, JVM ayarları, modlar ve oyun logu.
//! Kanıt yetersizse "belirsiz" der; uydurma neden vermez.

use crate::content::load_index;
use crate::error::Result;
use crate::features::{norm, PerfSession, CONFLICTS};
use crate::instance::{Instance, InstanceManager, LoaderKind};
use crate::state::AppState;
use serde::Serialize;
use std::path::Path;

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct StutterFix {
    /// "memory" | "jvm" | "render" | "fps-pack"
    pub kind: String,
    pub label: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StutterCause {
    /// memoryPressure | heapTooBig | jvmOverride | modConflict | serverTick | shaders | renderDistance | noPerfMods
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub evidence: Vec<String>,
    /// "high" | "medium"
    pub confidence: String,
    pub fix: Option<StutterFix>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StutterReport {
    /// Boşsa neden belirsiz: veri yetersiz ya da belirgin bir sorun yok
    pub causes: Vec<StutterCause>,
    pub summary: String,
    pub has_data: bool,
}

const GC_FLAGS: [&str; 7] = ["-Xmx", "-Xms", "-XX:+UseG1GC", "-XX:+UseZGC", "-XX:+UseParallelGC", "-XX:+UseSerialGC", "-XX:MaxGCPauseMillis"];

fn is_gc_flag(a: &str) -> bool {
    GC_FLAGS.iter().any(|f| a.starts_with(f))
}

fn last_session(state: &AppState, id: &str) -> Option<PerfSession> {
    let list: Vec<PerfSession> = std::fs::read(state.paths.instance_dir(id).join("perf.json")).ok().and_then(|b| serde_json::from_slice(&b).ok())?;
    list.into_iter().rev().find(|s| s.in_world_secs >= 20)
}

/// logs/latest.log içinde sunucu tıkının yetişemediği uyarıları sayar
fn cant_keep_up(game_dir: &Path) -> usize {
    std::fs::read_to_string(game_dir.join("logs").join("latest.log")).map(|t| t.matches("Can't keep up").count()).unwrap_or(0)
}

pub fn diagnose(state: &AppState, inst: &Instance) -> StutterReport {
    let t = crate::i18n::t;
    let Some(s) = last_session(state, &inst.id) else {
        return StutterReport { causes: vec![], has_data: false, summary: t("Henüz yeterli ölçüm yok. Bu paketle dünyaya girip en az bir dakika oyna, sonra tekrar dene.") };
    };
    let game_dir = state.paths.instance_dir(&inst.id);
    let hw = crate::java::jvm::hardware();
    let index = load_index(&game_dir);
    let mut out: Vec<(u32, StutterCause)> = Vec::new();
    let mk = |kind: &str, title: String, detail: String, evidence: Vec<String>, high: bool, fix: Option<(&str, String)>| StutterCause {
        kind: kind.into(), title, detail, evidence, confidence: if high { "high" } else { "medium" }.into(),
        fix: fix.map(|(k, l)| StutterFix { kind: k.into(), label: l }),
    };
    let rec = crate::java::jvm::recommend_memory(&hw, index.len());

    if s.mem_peak_pct >= 88.0 {
        out.push((5, mk("memoryPressure", t("Bellek yetmiyor"), t("Oyun ayrılan belleğin neredeyse tamamını kullanıyor; çöp toplayıcı sık çalışıp oyunu durduruyor."),
            vec![crate::i18n::tf("Bellek tepe noktası %{0} ({1} MB ayrılmış)", &[&(s.mem_peak_pct.round() as u32), &s.mem_max_mb])], s.mem_peak_pct >= 95.0,
            Some(("memory", crate::i18n::tf("Belleği {0} MB yap", &[&rec]))))));
    }
    if let Some(mb) = inst.memory_mb {
        if hw.total_memory_mb > 0 && (mb as f64) > hw.total_memory_mb as f64 * 0.7 {
            out.push((4, mk("heapTooBig", t("Ayrılan bellek fazla"), t("Oyuna bilgisayarın belleğinin çoğu verilmiş; sistem diske taşmaya başlayıp takılabilir."),
                vec![crate::i18n::tf("{0} MB ayrılmış, bilgisayarda toplam {1} MB var", &[&mb, &hw.total_memory_mb])], true,
                Some(("memory", crate::i18n::tf("Belleği {0} MB yap", &[&rec]))))));
        }
    }
    let flags: Vec<&String> = inst.extra_jvm_args.iter().filter(|a| is_gc_flag(a)).collect();
    if !flags.is_empty() {
        out.push((3, mk("jvmOverride", t("Elle yazılmış JVM bayrakları"), t("Bellek ya da çöp toplayıcı bayrakları el ile ayarlanmış; West Client'ın donanıma göre seçtiği ayarın yerine geçiyor ve takılma yapabilir."),
            vec![flags.iter().map(|f| f.as_str()).collect::<Vec<_>>().join(" ")], false,
            Some(("jvm", t("Bu bayrakları kaldır"))))));
    }
    let titles: Vec<String> = index.iter().filter(|c| !c.file.ends_with(".disabled")).map(|c| norm(&c.title)).collect();
    for (a, others) in CONFLICTS {
        if titles.iter().any(|x| x.starts_with(a)) {
            if let Some(b) = others.iter().find(|b| titles.iter().any(|x| x.starts_with(*b))) {
                out.push((4, mk("modConflict", t("Çakışan modlar"), t("Aynı işi yapan iki mod birlikte çalışıyor; bu takılma ve hata yapar."),
                    vec![crate::i18n::tf("{0} ve {1} birlikte kurulu", &[a, b])], true, None)));
                break;
            }
        }
    }
    let ticks = cant_keep_up(&game_dir);
    if ticks > 5 {
        out.push((3, mk("serverTick", t("Oyun mantığı yetişemiyor"), t("Tek oyunculu dünya her karede yetişemiyor; takılma çizimden değil, dünya hesaplamasından geliyor. Simülasyon mesafesini düşürmek ya da Lithium kurmak yardımcı olur."),
            vec![crate::i18n::tf("Günlükte {0} kez \"Can't keep up\" uyarısı var", &[&ticks])], ticks > 30,
            Some(("render", t("Görüş mesafesini düşür"))))));
    }
    if s.shaders && s.fps_low1 < 30.0 {
        out.push((3, mk("shaders", t("Shader çok ağır"), t("Shader'lar ekran kartını zorluyor; en kötü anlarda FPS çok düşüyor. Daha hafif bir profil seç ya da kapat."),
            vec![crate::i18n::tf("Shader açık, en kötü %1 anlarda {0} FPS", &[&(s.fps_low1.round() as u32)])], false, None)));
    }
    if s.render_distance > 16 {
        out.push((2, mk("renderDistance", t("Görüş mesafesi yüksek"), t("Yüksek görüş mesafesi her yeni parçada kare süresini uzatır."),
            vec![crate::i18n::tf("Görüş mesafesi {0} parça", &[&s.render_distance])], s.render_distance > 24,
            Some(("render", t("Görüş mesafesini düşür"))))));
    }
    let has_perf = titles.iter().any(|x| x.starts_with("sodium") || x.starts_with("embeddium"));
    if !has_perf && inst.loader.kind != LoaderKind::Vanilla {
        out.push((2, mk("noPerfMods", t("Performans modu yok"), t("Sodium ve benzeri modlar kare süresini belirgin kısaltır."), vec![t("Sodium/Embeddium kurulu değil")], false,
            Some(("fps-pack", t("FPS paketini kur"))))));
    }
    out.sort_by(|a, b| b.0.cmp(&a.0));
    let causes: Vec<StutterCause> = out.into_iter().map(|x| x.1).collect();
    let summary = if causes.is_empty() {
        t("Belirgin bir neden bulunamadı. Eldeki ölçümler yetersiz olabilir; birkaç oturum daha oynayıp tekrar dene.")
    } else {
        crate::i18n::tf("{0} olası neden bulundu, en olası olanı üstte.", &[&causes.len()])
    };
    StutterReport { causes, summary, has_data: true }
}

/// Önerilen düzeltmeyi uygular. "fps-pack" arayüzdeki mevcut pencereyle yapılır.
pub fn apply_fix(state: &AppState, id: &str, kind: &str) -> Result<()> {
    let mgr = InstanceManager::new(&state.paths);
    let mut inst = mgr.get(id)?;
    let game_dir = state.paths.instance_dir(id);
    match kind {
        "memory" => {
            let hw = crate::java::jvm::hardware();
            inst.memory_mb = Some(crate::java::jvm::recommend_memory(&hw, load_index(&game_dir).len()));
            mgr.save(&inst)?;
        }
        "jvm" => {
            inst.extra_jvm_args.retain(|a| !is_gc_flag(a));
            mgr.save(&inst)?;
        }
        "render" => crate::companion::apply_low_graphics(&game_dir)?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gc_flags_detected() {
        assert!(is_gc_flag("-Xmx8G"));
        assert!(is_gc_flag("-XX:+UseZGC"));
        assert!(!is_gc_flag("-Dfoo=bar"));
    }

    #[test]
    fn counts_server_lag_lines() {
        let d = std::env::temp_dir().join(format!("wc-stutter-{}", std::process::id()));
        std::fs::create_dir_all(d.join("logs")).unwrap();
        std::fs::write(d.join("logs/latest.log"), "Can't keep up! a\nok\nCan't keep up! b\n").unwrap();
        assert_eq!(cant_keep_up(&d), 2);
        std::fs::remove_dir_all(&d).ok();
        assert_eq!(cant_keep_up(&d), 0);
    }
}
