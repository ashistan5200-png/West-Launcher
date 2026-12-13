import { useEffect, useMemo, useState } from "react";
import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useNavigate, useSearchParams } from "react-router-dom";
import { ChevronDown, Clock, CloudDownload, Import, PackageOpen, LayoutGrid, Link2, List, Loader2, Play, Plus, Search, Square, Trash2 } from "lucide-react";
import { useOnboarding } from "@/stores/onboarding";
import clsx from "clsx";
import { useInstances } from "@/stores/instances";
import { useShallow } from "zustand/react/shallow";
import { useSettings } from "@/stores/settings";
import { InstanceIcon } from "@/components/InstanceIcon";
import { InstanceBanner } from "@/components/InstanceBanner";
import { CreateInstanceModal } from "@/components/CreateInstanceModal";
import type { Instance, LoaderKind } from "@/lib/types";
import { LOADER_LABEL, formatDuration, formatRelative } from "@/lib/format";
import { tx } from "@/lib/i18n";
import { Sk } from "@/components/ui/Skeleton";
import { api, isTauri } from "@/lib/ipc";
import { errorText } from "@/lib/format";
import { TrashModal } from "@/components/TrashModal";
import { JoinPackModal } from "@/components/features/JoinPackModal";
import { CloudRestoreModal } from "@/components/features/CloudBackup";

type Filter = "all" | "templates" | LoaderKind;
type Sort = "recent" | "name" | "played" | "created" | "version";
const VIEW_KEY = "west.library.view";
const SORT_KEY = "west.library.sort";
const get = (k: string, d: string) => { try { return localStorage.getItem(k) ?? d; } catch { return d; } };
const put = (k: string, v: string) => { try { localStorage.setItem(k, v); } catch { /* yok say */ } };

/** Sürüm numaralarını sayısal karşılaştır (1.21.11 > 1.21.2) */
const verCmp = (a: string, b: string) => {
  const x = a.split(/[.\-]/).map((n) => parseInt(n) || 0), y = b.split(/[.\-]/).map((n) => parseInt(n) || 0);
  for (let i = 0; i < Math.max(x.length, y.length); i++) if ((x[i] ?? 0) !== (y[i] ?? 0)) return (y[i] ?? 0) - (x[i] ?? 0);
  return 0;
};

export function LibraryPage() {
  const navigate = useNavigate();
  const [params, setParams] = useSearchParams();
  const instances = useInstances((s) => s.instances);
  const loaded = useInstances((s) => s.loaded);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<Filter>("all");
  const [view, setView] = useState<"grid" | "list">(get(VIEW_KEY, "grid") as "grid" | "list");
  const [sort, setSort] = useState<Sort>(get(SORT_KEY, "recent") as Sort);
  const [closed, setClosed] = useState<Set<string>>(new Set());
  const [join, setJoin] = useState(false);
  const [cloud, setCloud] = useState(false);
  const [trash, setTrash] = useState(false);
  // .mrpack / CurseForge .zip dosyasını pencereye bırak → modpack olarak kütüphaneye
  const [dragging, setDragging] = useState(false);
  const [dropMsg, setDropMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const refreshList = useInstances((s) => s.refresh);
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
        const packs = e.payload.paths.filter((p) => /\.(mrpack|zip)$/i.test(p));
        if (!packs.length) {
          setDropMsg({ ok: false, text: tx("Kütüphaneye yalnızca .mrpack (ya da CurseForge .zip) modpack dosyaları bırakılabilir.") });
          return;
        }
        for (const path of packs) {
          const name = path.split(/[\\/]/).pop() ?? path;
          setDropMsg({ ok: true, text: tx("{0} kuruluyor; ilerleme sağ altta.", name) });
          void api.importModpackFile(path)
            .then(async (inst) => { await refreshList(); setDropMsg({ ok: true, text: tx("{0} kütüphaneye eklendi.", inst.name) }); })
            .catch((err) => setDropMsg({ ok: false, text: errorText(err) }));
        }
      }
    });
    return () => void un.then((f) => f());
  }, [refreshList]);

  const filtered = useMemo(() => {
    const q = query.toLowerCase();
    const list = instances.filter((i) => {
      if (filter === "templates" ? !i.isTemplate : i.isTemplate) return false;
      if (filter !== "all" && filter !== "templates" && i.loader.kind !== filter) return false;
      return !q || i.name.toLowerCase().includes(q) || i.mcVersion.includes(q) || (i.group ?? "").toLowerCase().includes(q);
    });
    const by: Record<Sort, (a: Instance, b: Instance) => number> = {
      recent: (a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? ""),
      name: (a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: "base" }),
      played: (a, b) => b.totalPlaySecs - a.totalPlaySecs,
      created: (a, b) => b.created.localeCompare(a.created),
      version: (a, b) => verCmp(a.mcVersion, b.mcVersion),
    };
    return [...list].sort(by[sort]);
  }, [instances, query, filter, sort]);

  // Gruplar (instance ayarlarındaki "grup"); grubu olmayanlar en sonda
  const groups = useMemo(() => {
    const m = new Map<string, Instance[]>();
    for (const i of filtered) m.set(i.group || "", [...(m.get(i.group || "") ?? []), i]);
    return [...m.entries()].sort(([a], [b]) => (a === "" ? 1 : b === "" ? -1 : a.localeCompare(b)));
  }, [filtered]);
  const grouped = groups.length > 1 || (groups.length === 1 && groups[0][0] !== "");

  const counts = useMemo(() => {
    const c: Record<string, number> = { all: 0, templates: 0 };
    for (const i of instances) {
      if (i.isTemplate) c.templates++;
      else { c.all++; c[i.loader.kind] = (c[i.loader.kind] ?? 0) + 1; }
    }
    return c;
  }, [instances]);
  const filters: Filter[] = (["all", "fabric", "quilt", "forge", "neoforge", "vanilla", "templates"] as Filter[]).filter((f) => f === "all" || (counts[f] ?? 0) > 0);

  return (
    <div className="lib">
      <header className="rota-page-head">
        <div>
          <h1>{tx("Kütüphane")}</h1>
          <span className="muted small">{tx("{0} instance · toplam {1}", counts.all, formatDuration(instances.reduce((s, i) => s + i.totalPlaySecs, 0)))}</span>
        </div>
        <div className="rota-actions">
          <button className="btn btn-ghost btn-sm" onClick={() => useOnboarding.getState().openWizard()} title={tx("Modrinth App, CurseForge, Prism, MultiMC veya resmi launcher'dan")}>
            <Import size={15} /> {tx("Aktar")}
          </button>
          <button className="btn btn-ghost btn-sm" onClick={() => setJoin(true)} title={tx("Arkadaşının senkron kodundan paket kur")}><Link2 size={15} /> {tx("Kodla ekle")}</button>
          <button className="btn btn-ghost btn-sm" onClick={() => setCloud(true)} title={tx("West hesabındaki paket ve dünya yedeklerini bu bilgisayara al")}><CloudDownload size={15} /> {tx("Buluttan geri yükle")}</button>
          <button className="btn btn-ghost btn-sm" onClick={() => setTrash(true)} title={tx("Sildiğin paketler 30 gün burada saklanır")}><Trash2 size={15} /> {tx("Çöp Kutusu")}</button>
          <button className="btn btn-primary btn-sm" onClick={() => setParams({ new: "1" })}><Plus size={15} /> {tx("Yeni instance")}</button>
        </div>
      </header>

      <div className="lib-bar">
        <div className="search lib-search"><Search size={15} /><input placeholder={tx("Ad, sürüm ya da grup ara…")} value={query} onChange={(e) => setQuery(e.target.value)} /></div>
        <div className="lib-filters">
          {filters.map((f) => (
            <button key={f} className={clsx("fchip", filter === f && "on")} onClick={() => setFilter(f)}>
              {f === "all" ? tx("Tümü") : f === "templates" ? tx("Şablonlar") : LOADER_LABEL[f]} <span className="lib-count">{counts[f] ?? 0}</span>
            </button>
          ))}
        </div>
        <span className="grow" />
        <select className="bf-select lib-sort" value={sort} onChange={(e) => { setSort(e.target.value as Sort); put(SORT_KEY, e.target.value); }}>
          <option value="recent">{tx("Son oynanan")}</option>
          <option value="name">{tx("Ada göre")}</option>
          <option value="played">{tx("En çok oynanan")}</option>
          <option value="created">{tx("En yeni eklenen")}</option>
          <option value="version">{tx("Minecraft sürümü")}</option>
        </select>
        <div className="segmented mini lib-view">
          <button className={clsx(view === "grid" && "active")} title={tx("Kutucuk")} onClick={() => { setView("grid"); put(VIEW_KEY, "grid"); }}><LayoutGrid size={14} /></button>
          <button className={clsx(view === "list" && "active")} title={tx("Liste")} onClick={() => { setView("list"); put(VIEW_KEY, "list"); }}><List size={14} /></button>
        </div>
      </div>

      {filtered.length === 0 && !loaded ? (
        <div className="rota-grid" aria-busy>{[0, 1, 2, 3, 4, 5].map((i) => <div key={i} className="rota-card skel"><Sk className="sk-cover" /><div className="rota-card-body"><Sk w="60%" h={14} /><Sk w="40%" h={11} /></div></div>)}</div>
      ) : filtered.length === 0 ? (
        <div className="lib-empty">
          <p className="muted">{instances.length ? tx("Eşleşen instance yok.") : tx("Henüz instance yok.")}</p>
          {!instances.length && <button className="btn btn-primary" onClick={() => setParams({ new: "1" })}><Plus size={15} /> {tx("İlk instance'ını oluştur")}</button>}
        </div>
      ) : (
        groups.map(([g, list]) => (
          <section key={g || "_"} className="lib-group">
            {grouped && (
              <button className="lib-group-head" onClick={() => setClosed((c) => { const n = new Set(c); if (n.has(g)) n.delete(g); else n.add(g); return n; })}>
                <ChevronDown size={15} className={clsx(closed.has(g) && "rot")} /> {g || tx("Grupsuz")} <span className="muted small">{list.length}</span>
              </button>
            )}
            {!closed.has(g) && (view === "grid"
              ? <div className="rota-grid">{list.map((i) => <Tile key={i.id} i={i} />)}</div>
              : (
                <div className="lib-table">
                  <div className="lib-tr lib-th"><span /><span>{tx("Ad")}</span><span>{tx("Yükleyici")}</span><span>{tx("Sürüm")}</span><span>{tx("Oyun süresi")}</span><span>{tx("Son oynama")}</span><span /></div>
                  {list.map((i) => <Row key={i.id} i={i} />)}
                </div>
              ))}
          </section>
        ))
      )}

      <CreateInstanceModal open={params.get("new") === "1"} onClose={() => setParams({})} onCreated={(id) => navigate(`/instance/${id}`)} />
      {join && <JoinPackModal onClose={() => setJoin(false)} />}
      {cloud && <CloudRestoreModal onClose={() => setCloud(false)} />}
      {trash && <TrashModal onClose={() => setTrash(false)} />}
      {dragging && <div className="drop-overlay"><PackageOpen size={34} /><strong>{tx("Bırak, modpack olarak ekleyelim")}</strong><span className="muted small">{tx(".mrpack · CurseForge .zip")}</span></div>}
      {dropMsg && <div className={clsx("lib-drop-msg", !dropMsg.ok && "bad")} onClick={() => setDropMsg(null)}>{dropMsg.text}</div>}
    </div>
  );
}

function usePlay(i: Instance) {
  const { running, launching, launch, kill } = useInstances(useShallow((s) => ({ running: s.running, launching: s.launching, launch: s.launch, kill: s.kill })));
  const offlineName = useSettings((s) => s.offlineName);
  const r = running[i.id] !== undefined, l = !!launching[i.id];
  const toggle = (e: React.MouseEvent) => { e.stopPropagation(); if (r) void kill(i.id); else if (!l) void launch(i.id, offlineName); };
  return { r, l, toggle };
}

function PlayBtn({ i, cls }: { i: Instance; cls: string }) {
  const { r, l, toggle } = usePlay(i);
  return (
    <button className={clsx(cls, r && "stop")} disabled={l} onClick={toggle} aria-label={r ? tx("Durdur") : tx("Oyna")}>
      {l ? <Loader2 size={15} className="spin" /> : r ? <Square size={12} fill="currentColor" /> : <Play size={15} fill="currentColor" />}
    </button>
  );
}

function Tile({ i }: { i: Instance }) {
  const navigate = useNavigate();
  const { r } = usePlay(i);
  return (
    <div className={clsx("rota-card", r && "running")}>
      <button className="rota-card-cover" onClick={() => navigate(`/instance/${i.id}`)} aria-label={tx("{0} instance'ını aç", i.name)}>
        <InstanceBanner instance={i} className="rota-cover-img" />
      </button>
      <div className="rota-card-body">
        <div className="grow">
          <strong className="truncate">{i.name}</strong>
          <span className="muted small truncate">
            {LOADER_LABEL[i.loader.kind]} {i.mcVersion} · {r ? tx("Oynanıyor") : i.totalPlaySecs > 0 ? formatDuration(i.totalPlaySecs) : formatRelative(i.lastPlayed)}
          </span>
        </div>
        {i.isTemplate ? <FromTemplate i={i} /> : <PlayBtn i={i} cls="rota-mini" />}
      </div>
    </div>
  );
}

/** Şablon kartında: bu şablondan yeni bir instance oluştur ve aç */
function FromTemplate({ i }: { i: Instance }) {
  const navigate = useNavigate();
  const refresh = useInstances((s) => s.refresh);
  const [busy, setBusy] = useState(false);
  return (
    <button
      className="rota-mini"
      title={tx("Bu şablondan yeni instance oluştur")}
      aria-label={tx("Bu şablondan yeni instance oluştur")}
      disabled={busy}
      onClick={async () => {
        setBusy(true);
        try {
          const created = await api.createFromTemplate(i.id, i.name.replace(/ şablonu$/, ""));
          await refresh();
          navigate(`/instance/${created.id}`);
        } catch (e) {
          useInstances.setState({ error: errorText(e) });
        } finally {
          setBusy(false);
        }
      }}
    >
      {busy ? <Loader2 size={15} className="spin" /> : <Plus size={15} />}
    </button>
  );
}

function Row({ i }: { i: Instance }) {
  const navigate = useNavigate();
  const { r } = usePlay(i);
  return (
    <div className={clsx("lib-tr", r && "running")} onClick={() => navigate(`/instance/${i.id}`)}>
      <InstanceIcon instance={i} size={28} />
      <strong className="truncate">{i.name}</strong>
      <span><span className={`loader-badge ${i.loader.kind}`}>{LOADER_LABEL[i.loader.kind]}</span></span>
      <span className="muted">{i.mcVersion}</span>
      <span className="muted">{i.totalPlaySecs > 0 ? formatDuration(i.totalPlaySecs) : "—"}</span>
      <span className="muted"><Clock size={12} /> {formatRelative(i.lastPlayed)}</span>
      <PlayBtn i={i} cls="lib-play inline" />
    </div>
  );
}
