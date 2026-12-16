import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useNavigate } from "react-router-dom";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { open as openUrl } from "@tauri-apps/plugin-shell";
import {
  ArrowDownAZ, ArrowUpCircle, Box, Check, ChevronDown, Compass, Download, ExternalLink, Filter, FolderOpen, History, FolderUp, Loader2,
  Lock, LockOpen, MoreVertical, Paintbrush, Plus, RefreshCw, Search, Sparkles, Trash2, X, SlidersHorizontal, Eye, Columns2,
} from "lucide-react";
import clsx from "clsx";
import { ContentIcon } from "@/components/ContentIcon";
import { Menu, Switch } from "./Menu";
import { VersionPicker } from "./VersionPicker";
import { EDITABLE, FileEditor } from "./FileEditor";
import { PackPreview } from "./PackPreview";
import { useInstances } from "@/stores/instances";
import { api, isTauri } from "@/lib/ipc";
import { Modal } from "@/components/Modal";
import { ModesBar } from "./ModesBar";
import { PendingChanges, RestorePoints } from "./PendingChanges";
import type { ContentFile, FileEntry } from "@/lib/types";
import { askConfirm } from "@/components/ConfirmDialog";
import { tx } from "@/lib/i18n";
import { errorText } from "@/lib/format";

type KindFilter = "all" | "mod" | "resourcepack" | "shader";
type Extra = "updates" | "disabled" | "deps";
type Sort = "az" | "za" | "updates" | "size";

const KIND_ICON = { mod: Box, resourcepack: Paintbrush, shader: Sparkles } as const;
const KIND_LABEL = { mod: tx("Mod"), resourcepack: tx("Resource pack"), shader: tx("Shader") } as const;
const SORT_LABEL: Record<Sort, string> = { az: tx("Ad (A-Z)"), za: tx("Ad (Z-A)"), updates: tx("Güncellemesi olan önce"), size: tx("Boyut") };
const EXTRA_LABEL: Record<Extra, string> = { updates: tx("Güncellemesi olanlar"), disabled: tx("Kapalı olanlar"), deps: tx("Bağımlılık olarak gelenler") };

const fmtSize = (b: number) => (b >= 1 << 20 ? `${(b / (1 << 20)).toFixed(1)} MB` : `${Math.max(1, Math.round(b / 1024))} KB`);

export function ContentTab({ instanceId, locked }: { instanceId: string; locked: boolean }) {
  const navigate = useNavigate();
  const [items, setItems] = useState<ContentFile[] | null>(null);
  const [refreshing, setRefreshing] = useState(false);
  const [offline, setOffline] = useState(false);
  const [q, setQ] = useState("");
  const [kind, setKind] = useState<KindFilter>("all");
  const [extras, setExtras] = useState<Extra[]>([]);
  const [sort, setSort] = useState<Sort>("az");
  const [selected, setSelected] = useState<Set<string>>(new Set());
  const [busy, setBusy] = useState<Set<string>>(new Set());
  const [notice, setNotice] = useState<{ ok: boolean; text: string } | null>(null);
  const instance = useInstances((s) => s.instances.find((i) => i.id === instanceId) ?? null);
  const [picking, setPicking] = useState<ContentFile | null>(null);
  // Modun ayar dosyası (config/ altında adına göre bulunur) → form düzenleyici
  const [configs, setConfigs] = useState<FileEntry[]>([]);
  const [editing, setEditing] = useState<string | null>(null);
  const [previewing, setPreviewing] = useState<ContentFile[]>([]);
  const previewable = (c: ContentFile) => c.kind !== "mod" && c.source === "modrinth" && !!c.projectId;
  useEffect(() => {
    api.listFiles(instanceId, "config").then(setConfigs).catch(() => setConfigs([]));
  }, [instanceId]);
  const configOf = (c: ContentFile) => {
    if (c.kind !== "mod") return null;
    const norm = (x: string) => x.toLowerCase().replace(/[^a-z0-9]/g, "");
    const keys = [norm(c.title), norm(c.file.split(/[-_ .+]/)[0] ?? "")].filter((k) => k.length >= 3);
    return configs.find((e) => (e.dir || EDITABLE.test(e.name)) && keys.some((k) => norm(e.name).startsWith(k))) ?? null;
  };
  const openConfig = async (e: FileEntry) => {
    if (!e.dir) return setEditing(`config/${e.name}`);
    const inner = await api.listFiles(instanceId, `config/${e.name}`).catch(() => []);
    const f = inner.find((x) => !x.dir && EDITABLE.test(x.name));
    if (f) setEditing(`config/${e.name}/${f.name}`);
    else setNotice({ ok: false, text: tx("Bu modun düzenlenebilir ayar dosyası yok.") });
  };

  const refresh = useCallback(async () => {
    setRefreshing(true);
    try {
      setItems(await api.refreshContent(instanceId));
      setOffline(false);
    } catch {
      setOffline(true);
    } finally {
      setRefreshing(false);
    }
  }, [instanceId]);

  useEffect(() => {
    setItems(null);
    setSelected(new Set());
    api.listContent(instanceId).then(setItems).catch(() => setItems([]));
    void refresh();
  }, [instanceId, refresh]);

  const counts = useMemo(() => {
    const c = { all: 0, mod: 0, resourcepack: 0, shader: 0 };
    for (const i of items ?? []) if (!i.managed) { c.all++; c[i.kind]++; }
    return c;
  }, [items]);

  const view = useMemo(() => {
    const needle = q.trim().toLowerCase();
    const list = (items ?? []).filter((i) =>
      !i.managed &&
      (kind === "all" || i.kind === kind) &&
      (!needle || i.title.toLowerCase().includes(needle) || i.file.toLowerCase().includes(needle) || (i.author ?? "").toLowerCase().includes(needle)) &&
      (!extras.includes("updates") || i.update) &&
      (!extras.includes("disabled") || !i.enabled) &&
      (!extras.includes("deps") || i.dependencyOf),
    );
    const by = (a: ContentFile, b: ContentFile) => a.title.localeCompare(b.title, "tr", { sensitivity: "base" });
    return list.sort(sort === "za" ? (a, b) => by(b, a) : sort === "size" ? (a, b) => b.size - a.size : sort === "updates" ? (a, b) => Number(!!b.update) - Number(!!a.update) || by(a, b) : by);
  }, [items, q, kind, extras, sort]);

  const updatable = useMemo(() => (items ?? []).filter((i) => i.update && !i.managed), [items]);
  const selectedItems = view.filter((i) => selected.has(i.id));
  const allSelected = view.length > 0 && selectedItems.length === view.length;

  const mark = (ids: string[], on: boolean) => setBusy((b) => { const n = new Set(b); ids.forEach((id) => (on ? n.add(id) : n.delete(id))); return n; });
  const fail = (e: unknown) => setNotice({ ok: false, text: errorText(e) });

  const toggle = async (ids: string[], enabled: boolean) => {
    setItems((list) => list?.map((i) => (ids.includes(i.id) ? { ...i, enabled } : i)) ?? null);
    try {
      await api.setContentEnabled(instanceId, ids, enabled);
    } catch (e) {
      setItems((list) => list?.map((i) => (ids.includes(i.id) ? { ...i, enabled: !enabled } : i)) ?? null);
      fail(e);
    }
  };

  const remove = async (list: ContentFile[]) => {
    const msg = list.length === 1 ? tx("\"{0}\" kaldırılsın mı? Dosya çöp kutusuna taşınır.", list[0].title) : tx("{0} içerik kaldırılsın mı? Dosyalar çöp kutusuna taşınır.", list.length);
    if (!await askConfirm(msg)) return;
    const ids = list.map((i) => i.id);
    try {
      await api.deleteContent(instanceId, ids);
      setItems((l) => l?.filter((i) => !ids.includes(i.id)) ?? null);
      setSelected(new Set());
    } catch (e) {
      fail(e);
    }
  };

  const lockVersion = async (list: ContentFile[], on: boolean) => {
    const ids = list.filter((i) => i.projectId).map((i) => i.id);
    if (!ids.length) return;
    try {
      await api.setContentLock(instanceId, ids, on);
      setItems(await api.listContent(instanceId));
      setNotice({ ok: true, text: on ? tx("Sürüm kilitlendi: {0}. Bu içerik için güncelleme önerilmeyecek.", list.length === 1 ? list[0].title : list.length) : tx("Kilit açıldı: {0}.", list.length === 1 ? list[0].title : list.length) });
    } catch (e) {
      fail(e);
    }
  };

  const update = async (list: ContentFile[]) => {
    const ids = list.filter((i) => i.update).map((i) => i.id);
    if (!ids.length) return;
    mark(ids, true);
    setNotice(null);
    try {
      const r = await api.updateContent(instanceId, ids);
      const parts = [];
      if (r.updated.length) parts.push(tx("{0} içerik güncellendi; eski dosyalar yedeklendi.", r.updated.length));
      if (r.failed.length) parts.push(tx("Güncellenemeyenler: {0}", r.failed.join("; ")));
      setNotice({ ok: r.failed.length === 0, text: parts.join(" ") });
      setSelected(new Set());
      await refresh();
    } catch (e) {
      fail(e);
    } finally {
      mark(ids, false);
    }
  };

  const upload = async () => {
    const picked = await openDialog({ multiple: true, filters: [{ name: tx("Mod, paket, dünya veya şema"), extensions: ["jar", "zip", "litematic", "schem", "schematic", "nbt", "blueprint"] }] });
    const paths = Array.isArray(picked) ? picked : picked ? [picked] : [];
    if (!paths.length) return;
    await addPaths(paths);
  };

  const addPaths = async (paths: string[]) => {
    try {
      const added = await api.addContentFiles(instanceId, paths);
      const mods = added.filter((a) => a.startsWith("mods/")).length;
      // Mod dışındaki her şey oyun açıkken de hemen kullanılabilir; modlar sonraki açılışta yüklenir
      setNotice({ ok: true, text: lockedRef.current && mods > 0 ? tx("{0} dosya eklendi. Modlar oyunu bir sonraki açışında yüklenir; diğerleri şimdiden oyunda.", added.length) : lockedRef.current ? tx("{0} dosya eklendi; oyunu kapatmadan kullanabilirsin.", added.length) : tx("{0} dosya eklendi.", added.length) });
      await refresh();
    } catch (e) {
      fail(e);
    }
  };

  // Dosyaları pencereye sürükle-bırak: önce onay sorulur
  const [dragging, setDragging] = useState(false);
  const [dropped, setDropped] = useState<string[] | null>(null);
  const lockedRef = useRef(locked);
  lockedRef.current = locked;
  useEffect(() => {
    if (!isTauri()) return;
    let wv;
    try { wv = getCurrentWebview(); } catch { return; }
    const un = wv.onDragDropEvent((e) => {
      const t = e.payload.type;
      if (t === "enter" || t === "over") setDragging(true);
      else if (t === "leave") setDragging(false);
      else if (t === "drop") {
        setDragging(false);
        const paths = e.payload.paths.filter((p) => /\.(jar|zip|litematic|schem|schematic|nbt|blueprint)$/i.test(p));
        if (!paths.length) setNotice({ ok: false, text: tx("Eklenebilenler: .jar (mod), .zip (doku paketi, shader, dünya), .litematic / .schem / .nbt (şema).") });
        else setDropped(paths);
      }
    });
    return () => void un.then((f) => f());
  }, []);

  const reveal = async (c: ContentFile) => api.openPath(await api.filePath(instanceId, c.id.split("/")[0]));

  return (
    <div className="ctab">
      <div className="ctab-bar">
        <label className="ctab-search">
          <Search size={16} />
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder={tx("{0} proje içinde ara…", counts.all)} />
          {q && <button className="icon-btn sm" onClick={() => setQ("")} aria-label={tx("Temizle")}><X size={14} /></button>}
        </label>
        <button className="btn btn-ghost lg" onClick={() => void upload()}><FolderUp size={16} /> {tx("Dosya yükle")}</button>
        <button className="btn btn-ghost lg" onClick={() => navigate(`/browse?instance=${encodeURIComponent(instanceId)}`)}><Compass size={16} /> {tx("İçerik keşfet")}</button>
      </div>

      <PendingChanges instanceId={instanceId} onApplied={() => void refresh()} />
      <RestorePoints instanceId={instanceId} onRestored={() => void refresh()} />

      <ModesBar instanceId={instanceId} locked={locked} onApplied={() => void refresh()} onNotice={setNotice} />

      <div className="ctab-bar">
        <Menu
          align="left"
          trigger={(open) => <button className={clsx("btn btn-ghost", open && "pressed")}><ArrowDownAZ size={16} /> {SORT_LABEL[sort]} <ChevronDown size={14} /></button>}
          items={(Object.keys(SORT_LABEL) as Sort[]).map((s) => ({ label: SORT_LABEL[s], active: s === sort, icon: s === sort ? <Check size={14} /> : <span className="menu-gap" />, onClick: () => setSort(s) }))}
        />
        <span className="grow" />
        {offline && <span className="muted tiny">{tx("Modrinth'e ulaşılamadı; yerel bilgiler gösteriliyor")}</span>}
        {updatable.length > 0 && (
          <button className="btn-link accent" disabled={locked || busy.size > 0} onClick={() => void update(updatable)}>
            <Download size={16} /> {tx("Tümünü güncelle (")}{updatable.length})
          </button>
        )}
        <button className="btn-link" disabled={refreshing} onClick={() => void refresh()}>
          <RefreshCw size={16} className={clsx(refreshing && "spin")} /> {tx("Yenile")}
        </button>
      </div>

      <div className="ctab-filters">
        <Filter size={16} className="muted" />
        {(["all", "mod", "resourcepack", "shader"] as KindFilter[]).filter((k) => k === "all" || counts[k] > 0).map((k) => (
          <button key={k} className={clsx("fchip", kind === k && "on")} onClick={() => setKind(k)}>
            {k === "all" ? tx("Hepsi") : k === "mod" ? tx("Modlar") : k === "resourcepack" ? tx("Resource Pack") : tx("Shader")}
          </button>
        ))}
        <span className="vsep" />
        {extras.map((x) => (
          <button key={x} className="fchip on" onClick={() => setExtras((e) => e.filter((y) => y !== x))}>{EXTRA_LABEL[x]} <X size={13} /></button>
        ))}
        {extras.length < 3 && (
          <Menu
            align="left"
            trigger={() => <button className="fchip"><Plus size={14} /> {tx("Filtre")}</button>}
            items={(Object.keys(EXTRA_LABEL) as Extra[]).filter((x) => !extras.includes(x)).map((x) => ({ label: EXTRA_LABEL[x], onClick: () => setExtras((e) => [...e, x]) }))}
          />
        )}
      </div>

      {notice && (
        <div className={clsx("banner", notice.ok ? "banner-ok" : "banner-error", "row")}>
          <span className="grow">{notice.text}</span>
          <button className="icon-btn sm" onClick={() => setNotice(null)} aria-label={tx("Kapat")}><X size={14} /></button>
        </div>
      )}
      {locked && <div className="banner row"><span className="grow muted small">{tx("Oyun açıkken içerik açılıp kapatılamaz. Yeni doku paketi, shader, dünya ve şema ekleyebilirsin; oyunu kapatmadan kullanılır.")}</span></div>}

      <div className="ctable">
        <div className="ctable-head">
          <input type="checkbox" className="cbox" aria-label={tx("Hepsini seç")} checked={allSelected} onChange={() => setSelected(allSelected ? new Set() : new Set(view.map((i) => i.id)))} />
          {selectedItems.length ? (
            <div className="ctable-bulk">
              <strong>{selectedItems.length} {tx("seçili")}</strong>
              <button className="btn btn-sm btn-ghost" disabled={locked} onClick={() => void toggle(selectedItems.map((i) => i.id), true)}>{tx("Aç")}</button>
              <button className="btn btn-sm btn-ghost" disabled={locked} onClick={() => void toggle(selectedItems.map((i) => i.id), false)}>{tx("Kapat")}</button>
              {selectedItems.length === 2 && selectedItems.every(previewable) && <button className="btn btn-sm btn-ghost" onClick={() => setPreviewing(selectedItems)}><Columns2 size={14} /> {tx("Karşılaştır")}</button>}
              {selectedItems.some((i) => i.update) && <button className="btn btn-sm btn-ghost" disabled={locked} onClick={() => void update(selectedItems)}><ArrowUpCircle size={14} /> {tx("Güncelle")}</button>}
              <button className="btn btn-sm btn-danger-ghost" disabled={locked} onClick={() => void remove(selectedItems)}><Trash2 size={14} /> {tx("Kaldır")}</button>
            </div>
          ) : (
            <span className="ctable-title">{tx("Proje")}</span>
          )}
          <span className="ctable-actions-h">{tx("İşlemler")}</span>
        </div>

        {items === null ? (
          <div className="ctable-empty"><Loader2 size={18} className="spin" /> {tx("İçerik okunuyor…")}</div>
        ) : view.length === 0 ? (
          <div className="ctable-empty">
            {counts.all === 0 ? (
              <>
                <p>{tx("Bu instance'ta henüz içerik yok.")}</p>
                <button className="btn btn-primary" onClick={() => navigate(`/browse?instance=${encodeURIComponent(instanceId)}`)}><Compass size={15} /> {tx("İçerik keşfet")}</button>
              </>
            ) : <p className="muted">{tx("Filtreye uyan içerik yok.")}</p>}
          </div>
        ) : (
          view.map((c) => {
            const KIcon = KIND_ICON[c.kind];
            const working = busy.has(c.id);
            return (
              <div key={c.id} className={clsx("crow", !c.enabled && "off", selected.has(c.id) && "sel")}>
                <input
                  type="checkbox" className="cbox" aria-label={tx("{0} seç", c.title)} checked={selected.has(c.id)}
                  onChange={() => setSelected((s) => { const n = new Set(s); if (n.has(c.id)) n.delete(c.id); else n.add(c.id); return n; })}
                />
                <ContentIcon key={c.icon ?? c.id} src={c.icon} title={c.title} kind={c.kind} size={52} />
                <div className="crow-meta">
                  <div className="crow-title">
                    <KIcon size={16} className="muted" aria-label={KIND_LABEL[c.kind]} />
                    {c.projectId && c.source === "modrinth" ? (
                      <button className="crow-name truncate" title={tx("{0} · Keşfet'te aç", c.file)} onClick={() => navigate(`/browse?instance=${encodeURIComponent(instanceId)}&kind=${c.kind}&project=${encodeURIComponent(c.projectId!)}`)}>{c.title}</button>
                    ) : <strong className="truncate" title={c.file}>{c.title}</strong>}
                    {c.dependencyOf && <span className="chip" title={tx("{0} için kuruldu", c.dependencyOf)}>{tx("bağımlılık")}</span>}
                  </div>
                  <div className="crow-sub">
                    {c.author && (
                      <>
                        {c.authorAvatar ? <img className="avatar" src={c.authorAvatar} alt="" loading="lazy" /> : <span className="avatar ph">{c.author[0]?.toUpperCase()}</span>}
                        <span className="truncate">{c.author}</span>
                        <span className="dot" />
                      </>
                    )}
                    <span className="truncate">{c.version ?? fmtSize(c.size)}</span>
                    {c.update && <span className="upd-pill">→ {c.update.versionNumber}</span>}
                    {c.locked && <span className="chip"><Lock size={11} /> {tx("Sürüm kilitli")}</span>}
                  </div>
                </div>
                <div className="crow-actions">
                  {c.update ? (
                    <button className="icon-btn accent" disabled={locked || working} title={tx("Güncelle: {0}", c.update.versionNumber)} onClick={() => void update([c])}>
                      {working ? <Loader2 size={18} className="spin" /> : <ArrowUpCircle size={19} />}
                    </button>
                  ) : c.projectId && c.kind === "mod" && !c.managed ? (
                    <button className={clsx("icon-btn", c.locked && "accent")} title={c.locked ? tx("Kilidi aç: güncellemeler yeniden önerilsin") : tx("Bu sürümde kilitle")} aria-pressed={!!c.locked} onClick={() => void lockVersion([c], !c.locked)}>
                      {c.locked ? <Lock size={17} /> : <LockOpen size={17} />}
                    </button>
                  ) : <span className="icon-btn ghost-slot" />}
                  {c.projectId && c.source === "modrinth" ? (
                    <button className="icon-btn" disabled={locked} title={tx("Sürümü değiştir")} onClick={() => setPicking(c)}><History size={18} /></button>
                  ) : <span className="icon-btn ghost-slot" />}
                  <Switch on={c.enabled} disabled={locked} label={c.enabled ? tx("Kapat") : tx("Aç")} onChange={(v) => void toggle([c.id], v)} />
                  <button className="icon-btn" disabled={locked} title={tx("Kaldır")} onClick={() => void remove([c])}><Trash2 size={18} /></button>
                  <Menu
                    trigger={() => <button className="icon-btn" aria-label={tx("Daha fazla")}><MoreVertical size={18} /></button>}
                    items={[
                      ...(c.url ? [{ label: tx("Modrinth sayfasını aç"), icon: <ExternalLink size={14} />, onClick: () => void openUrl(c.url!) }] : []),
                      ...(c.projectId && c.source === "modrinth" ? [{ label: tx("Sürümü değiştir"), icon: <History size={14} />, disabled: locked, onClick: () => setPicking(c) }] : []),
                      ...(c.projectId && c.kind === "mod" && !c.managed ? [{ label: c.locked ? tx("Sürüm kilidini aç") : tx("Bu sürümde kilitle"), icon: c.locked ? <LockOpen size={14} /> : <Lock size={14} />, onClick: () => void lockVersion([c], !c.locked) }] : []),
                      ...(previewable(c) ? [{ label: tx("Önizle"), icon: <Eye size={14} />, onClick: () => setPreviewing([c]) }] : []),
                      ...(configOf(c) ? [{ label: tx("Ayarlarını düzenle"), icon: <SlidersHorizontal size={14} />, onClick: () => void openConfig(configOf(c)!) }] : []),
                      { label: tx("Klasörde göster"), icon: <FolderOpen size={14} />, onClick: () => void reveal(c) },
                      { label: c.enabled ? tx("Kapat") : tx("Aç"), icon: <span className="menu-gap" />, disabled: locked, onClick: () => void toggle([c.id], !c.enabled) },
                      { label: tx("Kaldır"), icon: <Trash2 size={14} />, danger: true, disabled: locked, onClick: () => void remove([c]) },
                    ]}
                  />
                </div>
              </div>
            );
          })
        )}
      </div>
      <FileEditor instanceId={instanceId} path={editing} onClose={() => setEditing(null)} />
      <PackPreview items={previewing} onClose={() => setPreviewing([])} />
      {instance && <VersionPicker instance={instance} item={picking} onClose={() => setPicking(null)} onChanged={(text) => { setNotice({ ok: true, text }); void refresh(); }} />}
      {dragging && !locked && (
        <div className="drop-overlay"><FolderUp size={34} /><strong>{tx("Bırak, bu instance'a ekleyelim")}</strong><span className="muted small">{tx(".jar modlar · .zip doku paketi, shader ve dünyalar · şemalar")}</span></div>
      )}
      <Modal open={!!dropped} onClose={() => setDropped(null)} title={tx("Dosyalar eklensin mi?")} width={460}
        footer={<><button className="btn btn-ghost" onClick={() => setDropped(null)}>{tx("Vazgeç")}</button><button className="btn btn-primary" onClick={() => { const p = dropped ?? []; setDropped(null); void addPaths(p); }}><Download size={15} /> {dropped?.length ?? 0} {tx("dosyayı ekle")}</button></>}>
        <p className="small">{tx("Bu dosyalar instance'a kopyalanacak. Yalnızca güvendiğin kaynaklardan indirdiğin dosyaları ekle.")}</p>
        <ul className="drop-list">{(dropped ?? []).map((p) => <li key={p}><Box size={14} /> <span className="truncate">{p.split(/[\\/]/).pop()}</span></li>)}</ul>
      </Modal>
    </div>
  );
}
