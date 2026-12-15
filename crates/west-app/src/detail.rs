//! Paket ayrıntı sayfası (Paket G): sekmeler, listeler ve düğmeler. Veriyi `svc/detail.rs` getirir, burada modellere basılır.

use crate::i18n::{tr, trf};
use crate::svc::{Edits, Loaded};
use crate::{App, BackupRow, ContentRow, DetailState, FileRow, LogLine, LogRow, PickItem, Services, WorldRow};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use west_core::content::datapacks::DataPack;
use west_core::content::manage::{ContentFile, FileEntry, LogFile, World, WorldBackup};
use west_core::content::Kind;
use west_core::instance::Instance;

const LIVE_MAX: usize = 5000;
const SHOW_MAX: usize = 2000;

thread_local! {
    static FILES: RefCell<Vec<ContentFile>> = const { RefCell::new(Vec::new()) };
    static DPS: RefCell<Vec<DataPack>> = const { RefCell::new(Vec::new()) };
    static HITS: RefCell<Vec<(String, String)>> = const { RefCell::new(Vec::new()) };
    static LOGS: RefCell<Vec<LogFile>> = const { RefCell::new(Vec::new()) };
    static LOG_RAW: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    static LIVE: RefCell<HashMap<String, VecDeque<String>>> = RefCell::new(HashMap::new());
    static DIRTY: Cell<bool> = const { Cell::new(false) };
    static TIMER: RefCell<Option<slint::Timer>> = const { RefCell::new(None) };
    static INST: RefCell<Option<Instance>> = const { RefCell::new(None) };
    static MC_LIST: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

// ───────────── saf yardımcılar (birim testli) ─────────────

pub fn size(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.1} GB", n as f64 / 1073741824.0)
    } else if n >= 1 << 20 {
        format!("{:.1} MB", n as f64 / 1048576.0)
    } else {
        format!("{} KB", (n / 1024).max(1))
    }
}

/// Log satırının düzeyi: 0 bilgi, 1 uyarı, 2 hata, 3 ayrıntı (hata ayıklama)
pub fn classify(line: &str) -> i32 {
    let l = line.trim_start();
    let u = line.to_uppercase();
    if u.contains("/FATAL]") || u.contains("/ERROR]") || u.contains("[ERROR]") || u.contains(" ERROR ") || u.contains("FATAL")
        || l.starts_with("Caused by") || l.starts_with("at ") || l.starts_with("Exception") || line.contains("Exception:") || line.contains("Exception in thread")
    {
        2
    } else if u.contains("/WARN]") || u.contains("[WARN]") || u.contains(" WARN ") || u.contains("WARNING") {
        1
    } else if u.contains("/DEBUG]") || u.contains("/TRACE]") || u.contains("[DEBUG]") || u.contains("[TRACE]") {
        3
    } else {
        0
    }
}

pub fn is_editable(name: &str) -> bool {
    let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
    matches!(ext.as_str(), "txt" | "json" | "json5" | "toml" | "cfg" | "conf" | "properties" | "yml" | "yaml" | "ini" | "xml" | "md" | "mcmeta" | "snbt" | "log" | "lang")
}

fn pick(key: &str, label: &str, sub: &str) -> PickItem {
    PickItem { key: key.into(), label: label.into(), sub: sub.into() }
}

fn color_of(s: &str) -> slint::Color {
    crate::data::hsl((crate::data::hash(s) % 360) as f32, 0.5, 0.42)
}

fn letter(s: &str) -> SharedString {
    s.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()).into()
}

fn sub_kind(sub: &str) -> Kind {
    match sub {
        "resourcepacks" => Kind::Resourcepack,
        "shaders" => Kind::Shader,
        _ => Kind::Mod,
    }
}

pub(crate) fn model<T: Clone + 'static>(v: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(v))
}

pub(crate) fn st(app: &App) -> DetailState<'_> {
    app.global::<DetailState>()
}

pub(crate) fn cur_id(app: &App) -> String {
    st(app).get_id().to_string()
}

fn is_running(id: &str) -> bool {
    crate::host::running_ids().iter().any(|r| r == id)
}

// ───────────── yükleme ve uygulama ─────────────

pub fn apply_loaded(app: &App, id: &str, l: Loaded) {
    if cur_id(app) != id {
        return;
    }
    let s = st(app);
    s.set_loading(false);
    s.set_has_icon(l.icon.is_some());
    if let Some(i) = &l.icon {
        s.set_icon_img(crate::ui_util::to_image(i));
    }
    s.set_has_banner(l.banner.is_some());
    if let Some(i) = &l.banner {
        s.set_banner_img(crate::ui_util::to_image(i));
    }
    fill_settings(app, &l.inst);
    let n_logs = l.logs.len();
    let info = vec![
        pick("", &tr("Minecraft"), &l.inst.mc_version),
        pick("", &tr("Yükleyici"), &match &l.inst.loader.version {
            Some(v) => format!("{} {v}", crate::data::loader_label(crate::data::loader_key(l.inst.loader.kind))),
            None => crate::data::loader_label(crate::data::loader_key(l.inst.loader.kind)).to_string(),
        }),
        pick("", &tr("Disk kullanımı"), &size(l.size)),
        pick("", &tr("Bellek"), &l.inst.memory_mb.map(|m| format!("{m} MB")).unwrap_or_else(|| tr("Otomatik"))),
        pick("", &tr("Java"), &l.inst.java_path.clone().unwrap_or_else(|| tr("Otomatik"))),
        pick("", &tr("Oluşturulma"), &l.inst.created.format("%d.%m.%Y").to_string()),
        pick("", &tr("Kayıtlı log"), &n_logs.to_string()),
    ];
    s.set_info(model(info));
    s.set_world_count(l.worlds.len() as i32);
    match &l.comp {
        Some(c) => {
            s.set_comp_ok(c.compatible && c.enabled);
            s.set_comp_fullbright(c.config.fullbright);
            s.set_comp_fps(c.config.fps_overlay);
        }
        None => s.set_comp_ok(false),
    }
    INST.with(|i| *i.borrow_mut() = Some(l.inst));
    FILES.with(|f| *f.borrow_mut() = l.files);
    render_content(app);
    apply_worlds_inner(app, l.worlds, l.backups);
    LOGS.with(|x| *x.borrow_mut() = l.logs);
    render_logs_list(app);
}

pub fn render_content(app: &App) {
    let s = st(app);
    let sub = s.get_sub().to_string();
    let q = s.get_query().to_lowercase();
    let (mut mods, mut res, mut sh) = (0, 0, 0);
    let mut rows: Vec<ContentRow> = Vec::new();
    FILES.with(|f| {
        for c in f.borrow().iter() {
            match c.kind {
                Kind::Mod => mods += 1,
                Kind::Resourcepack => res += 1,
                Kind::Shader => sh += 1,
                _ => {}
            }
        }
        if sub != "datapacks" {
            let want = sub_kind(&sub);
            for c in f.borrow().iter().filter(|c| c.kind == want) {
                if !q.is_empty() && !c.title.to_lowercase().contains(&q) && !c.file.to_lowercase().contains(&q) {
                    continue;
                }
                let sub_txt = [c.version.clone().unwrap_or_default(), c.author.clone().unwrap_or_default(), size(c.size)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ");
                rows.push(ContentRow {
                    id: c.id.clone().into(),
                    title: c.title.clone().into(),
                    sub: if c.managed { format!("{sub_txt} · {}", tr("West yönetir")) } else { sub_txt }.into(),
                    on: c.enabled,
                    color: color_of(&c.title),
                    letter: letter(&c.title),
                    update: c.update.as_ref().map(|u| u.version_number.clone()).unwrap_or_default().into(),
                    managed: c.managed,
                    versionable: c.project_id.is_some() && !c.managed,
                });
            }
        }
    });
    let updates = FILES.with(|f| f.borrow().iter().filter(|c| c.update.is_some() && !c.managed).count());
    if sub == "datapacks" {
        DPS.with(|d| {
            for p in d.borrow().iter() {
                if !q.is_empty() && !p.name.to_lowercase().contains(&q) {
                    continue;
                }
                rows.push(ContentRow {
                    id: p.file.clone().into(),
                    title: p.name.clone().into(),
                    sub: [p.description.clone().unwrap_or_default(), size(p.size)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ").into(),
                    on: p.enabled,
                    color: color_of(&p.name),
                    letter: letter(&p.name),
                    update: "".into(),
                    managed: false,
                    versionable: false,
                });
            }
        });
    }
    s.set_mod_count(mods);
    s.set_res_count(res);
    s.set_shader_count(sh);
    s.set_updates(if sub == "datapacks" { 0 } else { updates as i32 });
    s.set_dp_count(DPS.with(|d| d.borrow().len()) as i32);
    s.set_content(model(rows));
}

fn apply_worlds_inner(app: &App, worlds: Vec<World>, backups: Vec<WorldBackup>) {
    let s = st(app);
    let rows: Vec<WorldRow> = worlds
        .iter()
        .map(|w| WorldRow {
            folder: w.folder.clone().into(),
            sub: format!(
                "{}{}",
                size(w.size),
                w.last_played.map(|t| format!(" · {}", crate::data::relative(chrono::DateTime::from_timestamp(t / if t > 1_000_000_000_000 { 1000 } else { 1 }, 0)))).unwrap_or_default()
            )
            .into(),
            color: color_of(&w.folder),
            letter: letter(&w.folder),
        })
        .collect();
    let brows: Vec<BackupRow> = backups
        .iter()
        .map(|b| BackupRow {
            file: b.file.clone().into(),
            world: b.world.clone().into(),
            sub: format!("{} · {}", size(b.size), crate::data::relative(chrono::DateTime::from_timestamp(if b.created > 1_000_000_000_000 { b.created / 1000 } else { b.created }, 0))).into(),
        })
        .collect();
    s.set_world_count(rows.len() as i32);
    // veri paketleri için dünya seçenekleri
    let dpw: Vec<PickItem> = worlds.iter().map(|w| pick(&w.folder, &w.folder, "")).collect();
    let cur = s.get_dp_world().to_string();
    if !dpw.iter().any(|w| w.key == cur.as_str()) {
        s.set_dp_world(dpw.first().map(|w| w.key.clone()).unwrap_or_default());
    }
    s.set_dp_worlds(model(dpw));
    s.set_worlds(model(rows));
    s.set_backups(model(brows));
    crate::detail_extra::render_cloud(app);
}

pub fn apply_worlds(app: &App, id: &str, w: Vec<World>, b: Vec<WorldBackup>) {
    if cur_id(app) == id {
        apply_worlds_inner(app, w, b);
    }
}

pub fn reload_worlds(app: &App, id: &str) {
    if let Some(s) = svc(app) {
        s.worlds_reload(id.to_string());
    }
}

fn render_logs_list(app: &App) {
    let id = cur_id(app);
    let mut rows: Vec<LogRow> = Vec::new();
    let live_n = LIVE.with(|l| l.borrow().get(&id).map(|q| q.len()).unwrap_or(0));
    if live_n > 0 || is_running(&id) {
        rows.push(LogRow { path: "live".into(), title: tr("Canlı oyun günlüğü").into(), sub: trf("{0} satır", &[&live_n.to_string()]).into(), crash: false });
    }
    LOGS.with(|l| {
        for f in l.borrow().iter() {
            let name = f.path.rsplit(['/', '\\']).next().unwrap_or(&f.path).to_string();
            rows.push(LogRow {
                path: f.path.clone().into(),
                title: name.into(),
                sub: format!("{} · {}", size(f.size), crate::data::relative(chrono::DateTime::from_timestamp(f.modified / if f.modified > 1_000_000_000_000 { 1000 } else { 1 }, 0))).into(),
                crash: f.crash,
            });
        }
    });
    st(app).set_logs(model(rows));
}

pub fn apply_logs(app: &App, id: &str, l: Vec<LogFile>) {
    if cur_id(app) == id {
        LOGS.with(|x| *x.borrow_mut() = l);
        render_logs_list(app);
    }
}

pub fn render_lines(app: &App) {
    let s = st(app);
    let q = s.get_log_query().to_lowercase();
    let id = cur_id(app);
    let sel = s.get_log_sel().to_string();
    let raw: Vec<String> = if sel == "live" {
        LIVE.with(|l| l.borrow().get(&id).map(|d| d.iter().cloned().collect()).unwrap_or_default())
    } else {
        LOG_RAW.with(|r| r.borrow().clone())
    };
    let lines: Vec<LogLine> = raw
        .iter()
        .filter(|l| q.is_empty() || l.to_lowercase().contains(&q))
        .rev()
        .take(SHOW_MAX)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .map(|l| LogLine { text: l.replace('\t', "    ").into(), level: classify(l) })
        .collect();
    s.set_lines(model(lines));
    s.set_log_scroll(s.get_log_scroll() + 1);
}

pub fn apply_log_text(app: &App, id: &str, path: &str, r: Result<String, String>) {
    if cur_id(app) != id || st(app).get_log_sel() != path {
        return;
    }
    st(app).set_log_busy(false);
    match r {
        Ok(t) => LOG_RAW.with(|x| *x.borrow_mut() = t.lines().map(str::to_string).collect()),
        Err(e) => {
            LOG_RAW.with(|x| x.borrow_mut().clear());
            crate::ui_util::toast(app, "error", &e);
        }
    }
    render_lines(app);
}

pub fn set_log_busy(app: &App, b: bool) {
    st(app).set_log_busy(b);
}

pub fn after_share(app: &App, r: Result<String, String>) {
    st(app).set_log_busy(false);
    match r {
        Ok(url) => {
            let _ = arboard::Clipboard::new().and_then(|mut c| c.set_text(url.clone()));
            crate::ui_util::toast(app, "ok", &trf("Bağlantı panoya kopyalandı: {0}", &[&url]));
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

thread_local! {
    /// Son istenen klasör ve düzenlenecek dosya: gecikmiş yanıtlar yenisini ezmesin
    static WANT_FILES: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    static WANT_EDIT: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
}

pub fn want_files(path: &str) {
    WANT_FILES.with(|w| *w.borrow_mut() = path.to_string());
}

pub fn want_edit(rel: &str) {
    WANT_EDIT.with(|w| *w.borrow_mut() = rel.to_string());
}

pub fn apply_files(app: &App, id: &str, path: &str, r: Result<Vec<FileEntry>, String>) {
    if cur_id(app) != id || WANT_FILES.with(|w| *w.borrow() != path) {
        return;
    }
    let s = st(app);
    s.set_loading(false);
    match r {
        Ok(mut v) => {
            v.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            s.set_path(path.into());
            s.set_files(model(
                v.into_iter()
                    .map(|f| FileRow { sub: if f.dir { "".into() } else { size(f.size).into() }, editable: !f.dir && is_editable(&f.name), dir: f.dir, name: f.name.into() })
                    .collect(),
            ));
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

pub fn apply_edit(app: &App, id: &str, rel: &str, r: Result<String, String>) {
    if cur_id(app) != id || WANT_EDIT.with(|w| *w.borrow() != rel) {
        return;
    }
    let s = st(app);
    match r {
        Ok(t) => {
            s.set_edit_path(rel.into());
            s.set_edit_text(t.into());
            s.set_edit_dirty(false);
            s.set_editing(true);
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

pub fn after_save(app: &App, r: Result<(), String>) {
    match r {
        Ok(()) => {
            st(app).set_edit_dirty(false);
            crate::ui_util::toast(app, "ok", &tr("Kaydedildi"));
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

// ───────────── içerik sonuçları ─────────────

pub fn report(app: &App, r: Result<String, String>) {
    match r {
        Ok(m) => crate::ui_util::toast(app, "ok", &m),
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

/// İçerik işleminden sonra listeyi yeniler (hata varsa bildirir)
pub fn after_content(app: &App, id: &str, r: Result<(), String>, ok_msg: Option<String>) {
    match r {
        Ok(()) => {
            if let Some(m) = ok_msg {
                crate::ui_util::toast(app, "ok", &m);
            }
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
    if cur_id(app) == id {
        if let Some(s) = svc(app) {
            s.detail_load(id.to_string());
            if st(app).get_sub() == "datapacks" {
                s.datapacks(id.to_string(), st(app).get_dp_world().to_string());
            }
        }
    }
}

pub fn after_datapack(app: &App, id: &str, world: &str, r: Result<(), String>, ok_msg: Option<String>) {
    match r {
        Ok(()) => {
            if let Some(m) = ok_msg {
                crate::ui_util::toast(app, "ok", &m);
            }
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
    if let Some(s) = svc(app) {
        s.datapacks(id.to_string(), world.to_string());
    }
}

pub fn on_datapacks(app: &App, id: &str, world: &str, r: Result<Vec<DataPack>, String>) {
    if cur_id(app) != id || st(app).get_dp_world() != world {
        return;
    }
    match r {
        Ok(v) => DPS.with(|d| *d.borrow_mut() = v),
        Err(e) => {
            DPS.with(|d| d.borrow_mut().clear());
            crate::ui_util::toast(app, "error", &e);
        }
    }
    render_content(app);
}

pub fn on_refreshed(app: &App, id: &str, r: Result<Vec<ContentFile>, String>) {
    if cur_id(app) != id {
        return;
    }
    st(app).set_checking(false);
    match r {
        Ok(v) => {
            FILES.with(|f| *f.borrow_mut() = v);
            render_content(app);
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

/// (Minecraft sürümü, yükleyici anahtarı) — sürüm seçerken uyumluluk süzgeci
pub fn current_target() -> (String, String) {
    INST.with(|i| i.borrow().as_ref().map(|i| (i.mc_version.clone(), west_core::commands::content::loader_slug(i.loader.kind).unwrap_or_default())).unwrap_or_default())
}

/// Modrinth sürüm listesi (JSON dizisi) -> seçici
pub fn show_versions(app: &App, id: &str, file_id: &str, r: Result<serde_json::Value, String>, mc: &str, loader: &str) {
    if cur_id(app) != id {
        return;
    }
    let v = match r {
        Ok(v) => v,
        Err(e) => {
            crate::instance_ops::close_pick(app);
            return crate::ui_util::toast(app, "error", &e);
        }
    };
    let mut items = Vec::new();
    for ver in v.as_array().cloned().unwrap_or_default() {
        let has = |k: &str, want: &str| want.is_empty() || ver[k].as_array().map(|a| a.iter().any(|x| x.as_str() == Some(want))).unwrap_or(true);
        if !has("game_versions", mc) || !has("loaders", loader) {
            continue;
        }
        let vid = ver["id"].as_str().unwrap_or("").to_string();
        let num = ver["version_number"].as_str().unwrap_or("?").to_string();
        let name = ver["name"].as_str().unwrap_or("").to_string();
        let date = ver["date_published"].as_str().unwrap_or("").chars().take(10).collect::<String>();
        let typ = ver["version_type"].as_str().unwrap_or("");
        items.push(crate::instance_ops::Pick { key: vid, label: if name.is_empty() || name == num { num } else { format!("{num}  ({name})") }, sub: format!("{date} · {typ}") });
    }
    crate::instance_ops::fill_pick(app, items);
    let _ = file_id;
}

// ───────────── ayarlar sekmesi ─────────────

pub fn fill_settings(app: &App, i: &Instance) {
    let s = st(app);
    s.set_set_name(i.name.clone().into());
    s.set_set_mc(i.mc_version.clone().into());
    s.set_set_loader(crate::data::loader_key(i.loader.kind).into());
    s.set_set_loader_ver(i.loader.version.clone().unwrap_or_default().into());
    s.set_set_mem(i.memory_mb.map(|m| m.to_string()).unwrap_or_default().into());
    s.set_set_java(i.java_path.clone().unwrap_or_default().into());
    s.set_set_jvm(i.extra_jvm_args.join(" ").into());
    s.set_set_w(i.resolution.map(|r| r.0.to_string()).unwrap_or_default().into());
    s.set_set_h(i.resolution.map(|r| r.1.to_string()).unwrap_or_default().into());
    s.set_set_dirty(false);
}

fn edits(app: &App) -> Edits {
    let s = st(app);
    Edits {
        name: s.get_set_name().into(),
        mc: s.get_set_mc().into(),
        loader: s.get_set_loader().into(),
        loader_ver: s.get_set_loader_ver().into(),
        mem: s.get_set_mem().into(),
        java: s.get_set_java().into(),
        jvm: s.get_set_jvm().into(),
        w: s.get_set_w().into(),
        h: s.get_set_h().into(),
    }
}

pub fn after_settings_save(app: &App, r: Result<Instance, String>) {
    match r {
        Ok(i) => {
            crate::ui_util::toast(app, "ok", &tr("Ayarlar kaydedildi"));
            if cur_id(app) == i.id {
                fill_settings(app, &i);
                INST.with(|x| *x.borrow_mut() = Some(i.clone()));
                if let Some(s) = svc(app) {
                    s.detail_load(i.id.clone());
                }
            }
            crate::reload(app);
        }
        Err(e) => crate::ui_util::toast(app, "error", &e),
    }
}

pub fn show_mc_versions(app: &App, r: Result<Vec<west_core::core::manifest::ManifestEntry>, String>) {
    match r {
        Ok(v) => {
            MC_LIST.with(|m| *m.borrow_mut() = v.iter().map(|e| e.id.clone()).collect());
            crate::instance_ops::fill_pick(app, v.into_iter().map(|e| crate::instance_ops::Pick { sub: e.release_time.chars().take(10).collect(), label: e.id.clone(), key: e.id }).collect());
        }
        Err(e) => {
            crate::instance_ops::close_pick(app);
            crate::ui_util::toast(app, "error", &e);
        }
    }
}

pub fn show_loader_versions(app: &App, r: Result<Vec<west_core::instance::loaders::LoaderVersion>, String>, pick_it: bool) {
    match r {
        Ok(v) => {
            if pick_it {
                crate::instance_ops::fill_pick(app, v.into_iter().map(|x| crate::instance_ops::Pick { sub: if x.stable { tr("kararlı") } else { String::new() }, label: x.version.clone(), key: x.version }).collect());
            } else {
                let s = st(app);
                match v.iter().find(|x| x.stable).or_else(|| v.first()) {
                    Some(x) => s.set_set_loader_ver(x.version.clone().into()),
                    None => {
                        s.set_set_loader_ver("".into());
                        crate::ui_util::toast(app, "error", &tr("Bu Minecraft sürümü için yükleyici sürümü yok"));
                    }
                }
                s.set_set_dirty(true);
            }
        }
        Err(e) => {
            if pick_it {
                crate::instance_ops::close_pick(app);
            }
            crate::ui_util::toast(app, "error", &e);
        }
    }
}

pub fn show_java(app: &App, r: Result<Vec<west_core::java::JavaInstall>, String>) {
    match r {
        Ok(v) => crate::instance_ops::fill_pick(
            app,
            v.into_iter().map(|j| crate::instance_ops::Pick { key: j.path.display().to_string(), label: format!("Java {} ({})", j.major, j.version), sub: j.path.display().to_string() }).collect(),
        ),
        Err(e) => {
            crate::instance_ops::close_pick(app);
            crate::ui_util::toast(app, "error", &e);
        }
    }
}

pub fn after_delete(app: &App, id: &str) {
    if cur_id(app) == id && app.get_page() == 8 {
        app.set_page(1);
    }
}

// ───────────── açılış, canlı olaylar ─────────────

pub fn svc_of(app: &App) -> Option<Services> {
    svc(app)
}

/// Paket sayfasının içerik listesini diskten yeniden okur
pub fn reload_content(app: &App, id: &str) {
    if cur_id(app) == id {
        if let Some(s) = svc(app) {
            s.detail_load(id.to_string());
        }
    }
}

fn svc(app: &App) -> Option<Services> {
    let _ = app;
    SVC.with(|s| s.borrow().clone())
}

thread_local! {
    static SVC: RefCell<Option<Services>> = const { RefCell::new(None) };
}

/// Çalışma durumunu ayrıntı sayfasına yansıt (kütüphane yenilenince çağrılır)
pub fn sync_running(app: &App) {
    let id = cur_id(app);
    if id.is_empty() {
        return;
    }
    let r = is_running(&id);
    st(app).set_running(r);
    let mut inst = app.get_det_inst();
    if inst.id == id.as_str() && inst.running != r {
        inst.running = r;
        app.set_det_inst(inst);
    }
    if app.get_page() == 8 {
        render_logs_list(app);
    }
}

/// Paket bilgisini (ad, süre…) kütüphane listelerinden tazele
pub fn sync_inst(app: &App) {
    let id = cur_id(app);
    if id.is_empty() {
        return;
    }
    let found = app.get_lib_items().iter().find(|i| i.id == id.as_str()).or_else(|| app.get_instances().iter().find(|i| i.id == id.as_str()));
    if let Some(i) = found {
        app.set_det_inst(i);
    }
}

pub fn open(app: slint::Weak<App>, id: String) {
    let Some(a) = app.upgrade() else { return };
    let inst = a.get_lib_items().iter().find(|i| i.id == id.as_str()).or_else(|| a.get_instances().iter().find(|i| i.id == id.as_str()));
    if let Some(i) = inst {
        a.set_det_inst(i);
    }
    let s = st(&a);
    let same = s.get_id() == id.as_str();
    if !same {
        s.set_tab("general".into());
        s.set_sub("mods".into());
        s.set_query("".into());
        s.set_log_query("".into());
        s.set_log_sel("".into());
        s.set_log_title("".into());
        s.set_lines(model(vec![]));
        s.set_path("".into());
        s.set_files(model(vec![]));
        s.set_editing(false);
        s.set_content(model(vec![]));
        s.set_worlds(model(vec![]));
        s.set_backups(model(vec![]));
        s.set_logs(model(vec![]));
        s.set_dp_world("".into());
        s.set_has_icon(false);
        s.set_has_banner(false);
        crate::detail_extra::reset(&a);
        FILES.with(|f| f.borrow_mut().clear());
        DPS.with(|f| f.borrow_mut().clear());
    }
    s.set_id(id.clone().into());
    s.set_running(is_running(&id));
    s.set_loading(true);
    a.set_det_id(id.clone().into());
    a.set_page(8);
    if let Some(sv) = svc(&a) {
        sv.detail_load(id.clone());
        crate::detail_extra::on_open(&sv, &id);
        sv.detail_check_updates(id);
    }
}

pub fn on_game_log(app: &App, payload: serde_json::Value) {
    let (Some(id), Some(line)) = (payload["instanceId"].as_str(), payload["line"].as_str()) else { return };
    LIVE.with(|l| {
        let mut l = l.borrow_mut();
        let q = l.entry(id.to_string()).or_default();
        if q.len() >= LIVE_MAX {
            q.pop_front();
        }
        q.push_back(line.to_string());
    });
    if cur_id(app) == id && st(app).get_log_sel() == "live" {
        DIRTY.with(|d| d.set(true));
    }
}

pub fn on_game_exit(app: &App, payload: serde_json::Value) {
    sync_running(app);
    if let Some(id) = payload["instanceId"].as_str() {
        if cur_id(app) == id {
            if let Some(s) = svc(app) {
                s.logs_reload(id.to_string());
                s.worlds_reload(id.to_string());
            }
        }
    }
}

/// Oyun içi mod merkezi: "live-relaunch" değişiklikler uygulandıktan sonra aynı dünyaya/sunucuya geri açar,
/// "live-relaunched" oyun yeni oturumla açıldığında çalışıyor durumunu tazeler
pub fn on_live(app: &App, event: &str, payload: serde_json::Value) {
    if event == "live-relaunched" {
        crate::reload(app);
        sync_running(app);
        return;
    }
    let Some(id) = payload["instanceId"].as_str().map(str::to_string) else { return };
    let join = payload["join"].as_str().map(str::to_string);
    let Some(sv) = svc(app) else { return };
    let weak = app.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(400), move || {
        if weak.upgrade().is_some() {
            sv.launch(id, join);
        }
    });
}

// ───────────── düğmeler ─────────────

macro_rules! on {
    ($app:expr, $svc:expr, $reg:ident, |$a:ident, $s:ident $(, $arg:ident)*| $body:block) => {{
        let (weak, sv) = ($app.as_weak(), $svc.clone());
        $app.global::<DetailState>().$reg(move |$($arg),*| {
            if let (Some($a), Some($s)) = (weak.upgrade(), sv.as_ref()) {
                let _ = &$a;
                $body
            }
        });
    }};
}

fn locked(app: &App) -> bool {
    if is_running(&cur_id(app)) {
        crate::ui_util::toast(app, "info", &tr("Oyun açıkken bu işlem yapılamaz; önce oyunu kapat"));
        true
    } else {
        false
    }
}

fn find_file(id: &str) -> Option<(Option<String>, bool)> {
    FILES.with(|f| f.borrow().iter().find(|c| c.id == id).map(|c| (c.project_id.clone(), c.enabled)))
}

pub fn wire(app: &App, svc: Option<Services>) {
    SVC.with(|s| *s.borrow_mut() = svc.clone());
    let weak = app.as_weak();
    app.on_open_instance(move |id| open(weak.clone(), id.to_string()));

    // canlı günlük: yalnızca değişince, en çok ~3 kez/sn yenile
    TIMER.with(|t| {
        let timer = slint::Timer::default();
        let weak = app.as_weak();
        timer.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(330), move || {
            if DIRTY.with(|d| d.replace(false)) {
                if let Some(a) = weak.upgrade() {
                    render_lines(&a);
                    render_logs_list(&a);
                }
            }
        });
        *t.borrow_mut() = Some(timer);
    });

    let s = app.global::<DetailState>();
    let weak = app.as_weak();
    s.on_filter_edited(move || {
        if let Some(a) = weak.upgrade() {
            render_content(&a);
        }
    });
    let weak = app.as_weak();
    s.on_log_query_edited(move || {
        if let Some(a) = weak.upgrade() {
            render_lines(&a);
        }
    });
    let weak = app.as_weak();
    s.on_set_mem_step(move |d| {
        if let Some(a) = weak.upgrade() {
            let st = st(&a);
            let cur = st.get_set_mem().parse::<i32>().unwrap_or(4096);
            st.set_set_mem(((cur + d * 512).clamp(512, 65536)).to_string().into());
            st.set_set_dirty(true);
        }
    });
    let weak = app.as_weak();
    s.on_set_java_auto(move || {
        if let Some(a) = weak.upgrade() {
            st(&a).set_set_java("".into());
            st(&a).set_set_dirty(true);
        }
    });

    on!(app, svc, on_tab_changed, |a, sv, tab| {
        let id = cur_id(&a);
        match tab.as_str() {
            "files" if st(&a).get_files().row_count() == 0 => sv.files_list(id, st(&a).get_path().to_string()),
            "logs" => sv.logs_reload(id),
            _ => {}
        }
    });
    on!(app, svc, on_sub_changed, |a, sv, sub| {
        if sub == "datapacks" {
            let w = st(&a).get_dp_world().to_string();
            if !w.is_empty() {
                sv.datapacks(cur_id(&a), w);
            }
        }
        render_content(&a);
    });
    on!(app, svc, on_dp_world_picked, |a, sv, w| {
        st(&a).set_dp_world(w.clone());
        DPS.with(|d| d.borrow_mut().clear());
        render_content(&a);
        sv.datapacks(cur_id(&a), w.to_string());
    });
    on!(app, svc, on_dp_add, |a, sv| {
        let (id, world, sv) = (cur_id(&a), st(&a).get_dp_world().to_string(), sv.clone());
        crate::ui_util::pick_file(&tr("Veri paketi"), &["zip"], move |p| {
            if let Some(p) = p {
                sv.datapack_add(id, world, p.display().to_string());
            }
        });
    });
    on!(app, svc, on_dp_search, |a, sv| {
        let (id, world, sv2, weak) = (cur_id(&a), st(&a).get_dp_world().to_string(), sv.clone(), a.as_weak());
        crate::instance_ops::ask_text(&a, &tr("Modrinth'te veri paketi ara…"), &tr("Boş bırakırsan en çok indirilenler gelir."), &tr("Ara"), "", move |a, q| {
            let (sv3, id, world, weak) = (sv2.clone(), id.clone(), world.clone(), weak.clone());
            crate::instance_ops::open_pick_loading(a, &trf("Veri paketleri · {0}", &[&world]), {
                let (sv3, id, world, weak) = (sv3.clone(), id.clone(), world.clone(), weak.clone());
                move |_a, key| {
                    let Some(a) = weak.upgrade() else { return };
                    let title = HITS.with(|h| h.borrow().iter().find(|(k, _)| *k == key).map(|(_, t)| t.clone())).unwrap_or_default();
                    crate::ui_util::toast(&a, "info", &trf("\"{0}\" kuruluyor…", &[&title]));
                    sv3.datapack_install(id.clone(), world.clone(), key, title);
                }
            });
            sv3.datapack_search(id, q, |a, r| match r {
                Err(e) => {
                    crate::instance_ops::close_pick(a);
                    crate::ui_util::toast(a, "error", &e);
                }
                Ok(hits) => {
                    if hits.is_empty() {
                        crate::instance_ops::close_pick(a);
                        crate::ui_util::toast(a, "info", &tr("Bu Minecraft sürümüne uyan veri paketi bulunamadı."));
                        return;
                    }
                    HITS.with(|h| *h.borrow_mut() = hits.iter().map(|x| (x.id.clone(), x.title.clone())).collect());
                    crate::instance_ops::fill_pick(a, hits.into_iter().map(|x| crate::instance_ops::Pick { key: x.id, label: x.title, sub: x.description }).collect());
                }
            });
        });
    });
    on!(app, svc, on_content_refresh, |a, sv| {
        st(&a).set_checking(true);
        sv.detail_check_updates(cur_id(&a));
    });
    on!(app, svc, on_content_update_all, |a, sv| {
        if locked(&a) {
            return;
        }
        let ids: Vec<String> = FILES.with(|f| f.borrow().iter().filter(|c| c.update.is_some() && !c.managed).map(|c| c.id.clone()).collect());
        if !ids.is_empty() {
            crate::ui_util::toast(&a, "info", &tr("Güncelleniyor…"));
            sv.content_update(cur_id(&a), ids);
        }
    });
    on!(app, svc, on_content_update, |a, sv, fid| {
        if locked(&a) {
            return;
        }
        crate::ui_util::toast(&a, "info", &tr("Güncelleniyor…"));
        sv.content_update(cur_id(&a), vec![fid.to_string()]);
    });
    on!(app, svc, on_content_toggle, |a, sv, rid| {
        if locked(&a) {
            return;
        }
        let id = cur_id(&a);
        if st(&a).get_sub() == "datapacks" {
            let on = DPS.with(|d| d.borrow().iter().find(|p| p.file == rid.as_str()).map(|p| p.enabled).unwrap_or(true));
            sv.datapack_toggle(id, st(&a).get_dp_world().to_string(), rid.to_string(), !on);
        } else if let Some((_, on)) = find_file(&rid) {
            sv.content_set_enabled(id, vec![rid.to_string()], !on);
        }
    });
    on!(app, svc, on_content_delete, |a, sv, rid| {
        if locked(&a) {
            return;
        }
        let (id, rid) = (cur_id(&a), rid.to_string());
        let dp = st(&a).get_sub() == "datapacks";
        let world = st(&a).get_dp_world().to_string();
        let sv = sv.clone();
        crate::ui_util::confirm(&a, &tr("Silinsin mi?"), &trf("{0} kalıcı olarak silinecek.", &[&rid.rsplit('/').next().unwrap_or(&rid).to_string()]), &tr("Sil"), true, move |yes| {
            if yes {
                if dp {
                    sv.datapack_remove(id, world, rid);
                } else {
                    sv.content_delete(id, vec![rid]);
                }
            }
        });
    });
    on!(app, svc, on_content_version, |a, sv, rid| {
        if locked(&a) {
            return;
        }
        let Some((Some(project), _)) = find_file(&rid) else { return };
        let (id, rid) = (cur_id(&a), rid.to_string());
        let sv2 = sv.clone();
        let (id2, rid2) = (id.clone(), rid.clone());
        crate::instance_ops::open_pick_loading(&a, &tr("Sürüm seç"), move |_a, version| sv2.content_set_version(id2.clone(), rid2.clone(), version));
        sv.content_versions(id, project, rid);
    });
    on!(app, svc, on_content_add, |a, sv| {
        if locked(&a) {
            return;
        }
        let id = cur_id(&a);
        let sv = sv.clone();
        crate::ui_util::pick_file(&tr("Mod / paket dosyası"), &["jar", "zip"], move |p| {
            if let Some(p) = p {
                sv.content_add(id, vec![p.display().to_string()]);
            }
        });
    });
    on!(app, svc, on_content_discover, |a, _sv| {
        crate::browse::target_instance(&a, &cur_id(&a));
        a.set_page(2);
    });
    on!(app, svc, on_world_backup, |a, sv, f| {
        crate::ui_util::toast(&a, "info", &tr("Yedekleniyor…"));
        sv.world_backup(cur_id(&a), f.to_string());
    });
    on!(app, svc, on_world_delete, |a, sv, f| {
        if locked(&a) {
            return;
        }
        let (id, f, sv) = (cur_id(&a), f.to_string(), sv.clone());
        crate::ui_util::confirm(&a, &tr("Dünya silinsin mi?"), &trf("{0} Çöp Kutusu'na taşınır.", &[&f]), &tr("Sil"), true, move |yes| {
            if yes {
                sv.world_delete(id, f);
            }
        });
    });
    on!(app, svc, on_world_folder, |a, sv| { sv.open_rel(cur_id(&a), "saves".into()); });
    on!(app, svc, on_backups_folder, |a, sv| { sv.open_backups(cur_id(&a)); });
    on!(app, svc, on_backup_restore, |a, sv, file| {
        if locked(&a) {
            return;
        }
        let (id, file, sv) = (cur_id(&a), file.to_string(), sv.clone());
        crate::ui_util::confirm(&a, &tr("Yedek geri yüklensin mi?"), &tr("Aynı adlı dünya yedekteki haliyle değiştirilir."), &tr("Geri yükle"), true, move |yes| {
            if yes {
                sv.backup_restore(id, file);
            }
        });
    });
    on!(app, svc, on_log_open, |a, sv, path| {
        let s = st(&a);
        s.set_log_sel(path.clone());
        s.set_log_query("".into());
        if path == "live" {
            s.set_log_title(tr("Canlı oyun günlüğü").into());
            render_lines(&a);
        } else {
            s.set_log_title(path.rsplit(['/', '\\']).next().unwrap_or("").into());
            s.set_log_busy(true);
            s.set_lines(model(vec![]));
            sv.log_read(cur_id(&a), path.to_string());
        }
    });
    on!(app, svc, on_log_share, |a, sv| {
        let s = st(&a);
        let sel = s.get_log_sel().to_string();
        s.set_log_busy(true);
        crate::ui_util::toast(&a, "info", &tr("Yükleniyor…"));
        if sel == "live" {
            let text = LIVE.with(|l| l.borrow().get(&cur_id(&a)).map(|d| d.iter().cloned().collect::<Vec<_>>().join("\n")).unwrap_or_default());
            sv.log_share(cur_id(&a), None, Some(text));
        } else {
            sv.log_share(cur_id(&a), Some(sel), None);
        }
    });
    on!(app, svc, on_log_pack, |a, sv| {
        st(&a).set_log_busy(true);
        crate::ui_util::toast(&a, "info", &tr("Hata paketi hazırlanıyor…"));
        sv.log_pack(cur_id(&a));
    });
    on!(app, svc, on_log_folder, |a, sv| { sv.open_rel(cur_id(&a), "logs".into()); });
    on!(app, svc, on_file_open, |a, sv, name| {
        let s = st(&a);
        let cur = s.get_path().to_string();
        let rel = if cur.is_empty() { name.to_string() } else { format!("{cur}/{name}") };
        let dir = s.get_files().iter().find(|f| f.name == name).map(|f| f.dir).unwrap_or(false);
        if dir {
            s.set_loading(true);
            sv.files_list(cur_id(&a), rel);
        } else {
            sv.file_open(cur_id(&a), rel);
        }
    });
    on!(app, svc, on_file_up, |a, sv| {
        let cur = st(&a).get_path().to_string();
        let up = cur.rsplit_once('/').map(|x| x.0.to_string()).unwrap_or_default();
        sv.files_list(cur_id(&a), up);
    });
    on!(app, svc, on_file_edit, |a, sv, name| {
        let cur = st(&a).get_path().to_string();
        let rel = if cur.is_empty() { name.to_string() } else { format!("{cur}/{name}") };
        sv.file_read(cur_id(&a), rel);
    });
    on!(app, svc, on_file_save, |a, sv| {
        let s = st(&a);
        sv.file_write(cur_id(&a), s.get_edit_path().to_string(), s.get_edit_text().to_string());
    });
    on!(app, svc, on_file_close, |a, _sv| {
        st(&a).set_editing(false);
    });
    on!(app, svc, on_files_folder, |a, sv| { sv.open_rel(cur_id(&a), st(&a).get_path().to_string()); });
    on!(app, svc, on_set_save, |a, sv| {
        sv.instance_save(cur_id(&a), edits(&a));
    });
    on!(app, svc, on_set_pick_mc, |a, sv| {
        if locked(&a) {
            return;
        }
        let weak = a.as_weak();
        let sv2 = sv.clone();
        crate::instance_ops::open_pick_loading(&a, &tr("Minecraft sürümü"), move |_a, v| {
            if let Some(a) = weak.upgrade() {
                let s = st(&a);
                s.set_set_mc(v.into());
                s.set_set_dirty(true);
                let kind = s.get_set_loader().to_string();
                if kind != "vanilla" {
                    sv2.loader_versions(kind, s.get_set_mc().to_string(), false);
                }
            }
        });
        sv.mc_versions();
    });
    on!(app, svc, on_set_pick_loader_ver, |a, sv| {
        let weak = a.as_weak();
        crate::instance_ops::open_pick_loading(&a, &tr("Yükleyici sürümü"), move |_a, v| {
            if let Some(a) = weak.upgrade() {
                st(&a).set_set_loader_ver(v.into());
                st(&a).set_set_dirty(true);
            }
        });
        let s = st(&a);
        sv.loader_versions(s.get_set_loader().to_string(), s.get_set_mc().to_string(), true);
    });
    on!(app, svc, on_set_loader_picked, |a, sv, kind| {
        let s = st(&a);
        s.set_set_dirty(true);
        if kind == "vanilla" {
            s.set_set_loader_ver("".into());
        } else {
            s.set_set_loader_ver("".into());
            sv.loader_versions(kind.to_string(), s.get_set_mc().to_string(), false);
        }
    });
    on!(app, svc, on_set_pick_java, |a, sv| {
        let weak = a.as_weak();
        crate::instance_ops::open_pick_loading(&a, &tr("Java seç"), move |_a, v| {
            if let Some(a) = weak.upgrade() {
                st(&a).set_set_java(v.into());
                st(&a).set_set_dirty(true);
            }
        });
        sv.java_list();
    });
    on!(app, svc, on_set_image, |a, sv, kind| {
        let (id, kind, sv) = (cur_id(&a), kind.to_string(), sv.clone());
        crate::ui_util::pick_file(&tr("Görsel"), &["png", "jpg", "jpeg", "webp"], move |p| {
            if let Some(p) = p {
                sv.set_image(id, kind, p.display().to_string());
            }
        });
    });
    on!(app, svc, on_comp_toggle, |a, sv, which| {
        let s = st(&a);
        let cfg = {
            let mut c = west_core::companion::CompanionConfig::default();
            c.fullbright = s.get_comp_fullbright();
            c.fps_overlay = s.get_comp_fps();
            match which.as_str() {
                "fullbright" => c.fullbright = !c.fullbright,
                _ => c.fps_overlay = !c.fps_overlay,
            }
            c
        };
        s.set_comp_fullbright(cfg.fullbright);
        s.set_comp_fps(cfg.fps_overlay);
        sv.companion_set(cur_id(&a), cfg);
    });
    crate::detail_extra::wire(app, svc.clone());
    {
        let (weak, sv) = (app.as_weak(), svc.clone());
        s.on_act(move |action| {
            if let (Some(a), Some(sv)) = (weak.upgrade(), sv.as_ref()) {
                crate::instance_ops::do_action(&a, sv, action.as_str(), &cur_id(&a));
            }
        });
    }
}

// ───────────── önizleme ─────────────

pub fn demo(app: &App) {
    if let Some(i) = app.get_instances().iter().next() {
        app.set_det_inst(i.clone());
        app.set_det_id(i.id.clone());
        st(app).set_id(i.id);
    }
    let s = st(app);
    s.set_comp_ok(true);
    s.set_comp_fps(true);
    s.set_info(model(vec![
        pick("", "Minecraft", "1.21.11"),
        pick("", "Yükleyici", "Fabric 0.17.2"),
        pick("", "Disk kullanımı", "412.6 MB"),
        pick("", "Bellek", "Otomatik"),
        pick("", "Java", "Otomatik"),
        pick("", "Oluşturulma", "04.11.2026"),
        pick("", "Kayıtlı log", "6"),
    ]));
    s.set_mod_count(5);
    s.set_res_count(2);
    s.set_shader_count(1);
    s.set_dp_count(1);
    s.set_world_count(2);
    let c = |t: &str, sub: &str, on: bool, up: &str, v: bool| ContentRow {
        id: t.into(), title: t.into(), sub: sub.into(), on, color: color_of(t), letter: letter(t), update: up.into(), managed: false, versionable: v,
    };
    s.set_content(model(vec![
        c("Sodium", "0.6.13 · jellysquid3 · 1.2 MB", true, "0.6.14", true),
        c("Lithium", "0.14.8 · jellysquid3 · 640 KB", true, "", true),
        c("Iris Shaders", "1.8.12 · coderbot · 2.4 MB", false, "", true),
        c("Fabric API", "0.119 · modmuss50 · 2.1 MB", true, "0.120", true),
        c("Mod Menu", "14.0 · Prospector · 580 KB", true, "", true),
    ]));
    s.set_updates(2);
    let w = |f: &str, sub: &str| WorldRow { folder: f.into(), sub: sub.into(), color: color_of(f), letter: letter(f) };
    s.set_worlds(model(vec![w("Yeni Dünya", "84.3 MB · 1 saat önce"), w("Köy Projesi", "310.0 MB · 2 gün önce")]));
    s.set_backups(model(vec![
        BackupRow { file: "a".into(), world: "Köy Projesi".into(), sub: "280.1 MB · 3 gün önce".into() },
        BackupRow { file: "b".into(), world: "Yeni Dünya".into(), sub: "80.2 MB · 5 gün önce".into() },
    ]));
    s.set_dp_worlds(model(vec![pick("Yeni Dünya", "Yeni Dünya", ""), pick("Köy Projesi", "Köy Projesi", "")]));
    s.set_dp_world("Yeni Dünya".into());
    s.set_logs(model(vec![
        LogRow { path: "live".into(), title: "Canlı oyun günlüğü".into(), sub: "0 satır".into(), crash: false },
        LogRow { path: "latest.log".into(), title: "latest.log".into(), sub: "52 KB · 5 saat önce".into(), crash: false },
        LogRow { path: "crash".into(), title: "crash-2026-12-01.txt".into(), sub: "14 KB · 2 hafta önce".into(), crash: true },
    ]));
    s.set_log_sel("latest.log".into());
    s.set_log_title("latest.log".into());
    let demo_lines = [
        "[12:01:02] [main/INFO]: Loading Minecraft 1.21.11 with Fabric Loader 0.17.2",
        "[12:01:03] [main/INFO]: Loading 5 mods: fabric-api, sodium, lithium, iris, modmenu",
        "[12:01:04] [main/WARN]: Mixin apply for mod sodium failed, falling back",
        "[12:01:05] [main/DEBUG]: Reloading ResourceManager: vanilla, fabric",
        "[12:01:06] [Render thread/ERROR]: Failed to load shader pack: missing 'shaders.properties'",
        "java.lang.IllegalStateException: shader pack is incomplete",
        "\tat net.irisshaders.iris.Iris.loadShaderpack(Iris.java:312)",
        "[12:01:08] [Render thread/INFO]: Narrator library for x64 successfully loaded",
    ];
    s.set_lines(model(demo_lines.iter().map(|l| LogLine { text: (*l).into(), level: classify(l) }).collect()));
    s.set_path("config".into());
    s.set_files(model(vec![
        FileRow { name: "sodium-options.json".into(), sub: "2 KB".into(), dir: false, editable: true },
        FileRow { name: "lithium.properties".into(), sub: "1 KB".into(), dir: false, editable: true },
        FileRow { name: "iris".into(), sub: "".into(), dir: true, editable: false },
        FileRow { name: "logo.png".into(), sub: "12 KB".into(), dir: false, editable: false },
    ]));
    s.set_set_name("Hayatta Kalma".into());
    s.set_set_mc("1.21.11".into());
    s.set_set_loader("fabric".into());
    s.set_set_loader_ver("0.17.2".into());
    s.set_set_mem("4096".into());
    s.set_set_jvm("-XX:+UseG1GC -Dfile.encoding=UTF-8".into());
    s.set_set_w("1280".into());
    s.set_set_h("720".into());
    s.set_set_dirty(true);
    s.set_modes(model(vec![
        crate::ModeRow { id: "a".into(), name: "Build Modu".into(), sub: "5 açık, 1 kapalı".into(), on: true, keys: true },
        crate::ModeRow { id: "b".into(), name: "PvP".into(), sub: "3 açık, 3 kapalı".into(), on: false, keys: false },
    ]));
    s.set_sync_role("owner".into());
    s.set_sync_code("WST-K4P9-2XQ".into());
    s.set_sync_note(tr("Son yayın: 2 saat önce. Mod ekleyip çıkardıktan sonra \"Güncelle\"ye bas; arkadaşların değişikliği görür.").into());
    s.set_mr_extras(model(vec![pick("config", &tr("Mod ayarları (config)"), "1"), pick("options.txt", &tr("Oyun ayarları (options.txt)"), "")]));
    s.set_west_in(true);
    s.set_cloud_usage("34.0 MB / 250.0 MB".into());
    s.set_cloud(model(vec![
        crate::CloudRow { key: "pack".into(), title: "Paket (mod listesi ve ayarlar)".into(), sub: "Son yedek 2 gün önce · 120 KB".into(), ok: true },
        crate::CloudRow { key: "Yeni Dünya".into(), title: "Yeni Dünya".into(), sub: "84.3 MB · 1 saat önce".into(), ok: false },
    ]));
    s.set_jvm_reason("Fabric ve 5 mod için 4096 MB bellek ve G1GC önerilir.".into());
    s.set_jvm_preview("-Xmx4096M -XX:+UseG1GC -XX:+UnlockExperimentalVMOptions -XX:G1NewSizePercent=20 -XX:MaxGCPauseMillis=50".into());
}

pub fn shot(app: &App, tab: &str) {
    let s = st(app);
    s.set_tab(tab.into());
    match tab {
        "editing" => {
            s.set_tab("files".into());
            s.set_editing(true);
            s.set_edit_path("config/sodium-options.json".into());
            s.set_edit_text("{\n  \"quality\": {\n    \"weather_quality\": \"DEFAULT\"\n  }\n}".into());
        }
        "running" => {
            s.set_tab("content".into());
            s.set_running(true);
        }
        "logsbig" => {
            s.set_tab("logs".into());
            LOG_RAW.with(|r| *r.borrow_mut() = (1..=300).map(|i| format!("[12:{:02}:{:02}] [main/INFO]: satır {i}", i / 60, i % 60)).collect());
            render_lines(app);
        }
        "datapacks" => {
            s.set_tab("content".into());
            s.set_sub("datapacks".into());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_levels() {
        assert_eq!(classify("[12:00:01] [main/INFO]: Loading"), 0);
        assert_eq!(classify("[12:00:01] [main/WARN]: Mixin failed"), 1);
        assert_eq!(classify("[12:00:01] [Render thread/ERROR]: boom"), 2);
        assert_eq!(classify("java.lang.IllegalStateException: x"), 2);
        assert_eq!(classify("\tat net.minecraft.Foo.bar(Foo.java:1)"), 2);
        assert_eq!(classify("Caused by: java.io.IOException"), 2);
        assert_eq!(classify("[12:00:01] [main/DEBUG]: details"), 3);
        assert_eq!(classify("plain text"), 0);
    }

    #[test]
    fn editable_files() {
        assert!(is_editable("options.txt"));
        assert!(is_editable("sodium-options.JSON"));
        assert!(!is_editable("logo.png"));
        assert!(!is_editable("mod.jar"));
    }

    #[test]
    fn sizes() {
        assert_eq!(size(500), "1 KB");
        assert_eq!(size(3 * 1048576), "3.0 MB");
    }
}
