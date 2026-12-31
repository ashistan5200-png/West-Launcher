import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  ArrowLeft, ArrowRight, Check, Compass, Download, Eye, EyeOff, FolderInput, Gauge, Globe2, LayoutDashboard, Loader2, MonitorUp, Play, Plus, RefreshCw, RotateCcw, Server, SlidersHorizontal, Square, Wifi, WifiOff,
} from "lucide-react";
import clsx from "clsx";
import { useInstances } from "@/stores/instances";
import { useShallow } from "zustand/react/shallow";
import { useLaunchPhase } from "@/lib/launchPhase";
import { LaunchLine } from "@/components/LaunchStatus";
import { Sk, SkRows } from "@/components/ui/Skeleton";
import { useSettings } from "@/stores/settings";
import { useAccounts } from "@/stores/accounts";
import { useOnboarding } from "@/stores/onboarding";
import { useContent } from "@/stores/content";
import { InstanceBanner } from "@/components/InstanceBanner";
import { InstanceIcon } from "@/components/InstanceIcon";
import { Logo } from "@/components/Logo";
import { WrappedBanner } from "@/components/wrapped/Wrapped";
import { useWrapped } from "@/stores/wrapped";
import { ServerPrepModal } from "@/components/features/ServerPrepModal";
import { FpsPackModal } from "@/components/features/FpsPackModal";
import { api, events, isTauri } from "@/lib/ipc";
import type { ContentHit, HomeSummary, Instance, PatchNote, PerfReport, Screenshot, ServerProbe } from "@/lib/types";
import { LOADER_LABEL, errorText, formatCount, formatDuration, formatRelative } from "@/lib/format";
import { getLang, tx } from "@/lib/i18n";

/**
 * Ana sayfa: üstte kısa "Oyna" şeridi, altında iki sütun (kaldığın dünyalar · sunucuların, ikisinden de
 * doğrudan girilir), mod güncellemesi varsa tek satır uyarı; en altta gizlenebilen ikincil kartlar
 * (bu hafta, son oturum, haber, ekran görüntüleri, öne çıkan modpack'ler).
 */

type Extra = "week" | "perf" | "news" | "shots" | "packs";
type Island = "worlds" | "servers" | Extra;
type Size = "s" | "m" | "l";
const ISLANDS: Island[] = ["worlds", "servers", "week", "perf", "news", "shots", "packs"];
const ISLAND_LABEL: Record<Island, string> = {
  worlds: "Kaldığın dünyalar", servers: "Sunucuların",
  week: "Bu hafta", perf: "Son oturum", news: "Minecraft'ta yeni", shots: "Son ekran görüntüleri", packs: "Öne çıkan modpack'ler",
};
const DEFAULT_SIZE: Record<Island, Size> = { worlds: "m", servers: "m", week: "s", perf: "s", news: "s", shots: "m", packs: "m" };
const PROFILE_PX: Record<Size, number> = { s: 56, m: 84, l: 120 };
const SIZE_LABEL: Record<Size, string> = { s: "Küçük", m: "Orta", l: "Geniş" };
const PROFILE_LABEL: Record<Size, string> = { s: "Küçük", m: "Orta", l: "Büyük" };

interface Layout { order: Island[]; size: Partial<Record<Island, Size>>; hidden: Island[]; profile: Size }
const DEFAULT_LAYOUT: Layout = { order: ISLANDS, size: {}, hidden: [], profile: "m" };
const LAYOUT_KEY = "west.home.layout";
const HIDDEN_KEY = "west.home.hidden"; // eski sürümlerin gizleme listesi

const isIsland = (k: unknown): k is Island => ISLANDS.includes(k as Island);
const isSize = (k: unknown): k is Size => k === "s" || k === "m" || k === "l";

function loadLayout(): Layout {
  try {
    const raw = JSON.parse(localStorage.getItem(LAYOUT_KEY) ?? "null");
    if (raw && typeof raw === "object") {
      const order: Island[] = Array.isArray(raw.order) ? raw.order.filter(isIsland) : [];
      const size: Layout["size"] = {};
      for (const [k, v] of Object.entries(raw.size ?? {})) if (isIsland(k) && isSize(v)) size[k] = v;
      return {
        order: [...new Set([...order, ...ISLANDS])],
        size,
        hidden: Array.isArray(raw.hidden) ? raw.hidden.filter(isIsland) : [],
        profile: isSize(raw.profile) ? raw.profile : "m",
      };
    }
  } catch {
    /* bozuk kayıt: varsayılan */
  }
  try {
    const old = JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "[]");
    if (Array.isArray(old)) return { ...DEFAULT_LAYOUT, hidden: old.filter(isIsland) };
  } catch {
    /* yok */
  }
  return DEFAULT_LAYOUT;
}

/** Adacıkların sırası, boyutu, gizli olanlar ve profil resmi boyutu; yalnızca bu bilgisayarda saklanır. */
function useLayout() {
  const [layout, setLayout] = useState<Layout>(loadLayout);
  const save = (l: Layout) => {
    setLayout(l);
    try {
      localStorage.setItem(LAYOUT_KEY, JSON.stringify(l));
    } catch {
      /* gizli pencere vb. */
    }
  };
  const sizeOf = (k: Island): Size => layout.size[k] ?? DEFAULT_SIZE[k];
  return {
    layout,
    sizeOf,
    hide: (k: Island) => save({ ...layout, hidden: [...layout.hidden.filter((x) => x !== k), k] }),
    show: (k: Island) => save({ ...layout, hidden: layout.hidden.filter((x) => x !== k) }),
    showAll: () => save({ ...layout, hidden: [] }),
    setSize: (k: Island, v: Size) => save({ ...layout, size: { ...layout.size, [k]: v } }),
    setProfile: (v: Size) => save({ ...layout, profile: v }),
    /** Görünen komşusuyla yer değiştirir */
    move: (k: Island, dir: -1 | 1) => {
      const visible = layout.order.filter((x) => !layout.hidden.includes(x));
      const other = visible[visible.indexOf(k) + dir];
      if (!other) return;
      const order = [...layout.order];
      const a = order.indexOf(k), b = order.indexOf(other);
      [order[a], order[b]] = [order[b], order[a]];
      save({ ...layout, order });
    },
    reset: () => save(DEFAULT_LAYOUT),
  };
}

const fileSrc = (p: string) => (isTauri() ? convertFileSrc(p) : p);
const ago = (unixSecs: number) => formatRelative(unixSecs);

export function HomePage() {
  const navigate = useNavigate();
  const { instances, loaded, running, launching, launch, kill } = useInstances(useShallow((s) => ({ instances: s.instances, loaded: s.loaded, running: s.running, launching: s.launching, launch: s.launch, kill: s.kill })));
  const offlineName = useSettings((s) => s.offlineName);
  const playable = useMemo(
    () => instances.filter((i) => !i.isTemplate).sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? "")),
    [instances],
  );
  const hero = playable[0];
  const greet = useGreeting();
  const phase = useLaunchPhase(hero?.id);
  const [modal, setModal] = useState<null | "server" | "fps">(null);
  const [summary, setSummary] = useState<HomeSummary | null>(null);
  const [modCount, setModCount] = useState<number | null>(null);
  const [updates, setUpdates] = useState<string[]>([]);
  const [updating, setUpdating] = useState<"idle" | "busy" | "done" | string>("idle");
  const { layout, sizeOf, hide, show, showAll, setSize, setProfile, move, reset } = useLayout();
  const [editing, setEditing] = useState(false);
  const hidden = layout.hidden;

  useEffect(() => {
    if (isTauri()) void api.homeSummary().then(setSummary).catch(() => setSummary({ worlds: [], servers: [], week: { days: [0, 0, 0, 0, 0, 0, 0], total: 0, topInstance: null } }));
  }, [instances.length, Object.keys(running).length]); // oyun kapanınca tazele
  useEffect(() => {
    setModCount(null);
    setUpdates([]);
    setUpdating("idle");
    if (!hero || !isTauri()) return;
    void api.listContent(hero.id).then((c) => {
      if (!Array.isArray(c)) return;
      setModCount(c.filter((x) => x.kind === "mod" && x.enabled).length);
      setUpdates(c.filter((x) => x.update && x.enabled).map((x) => x.id));
    }).catch(() => {});
  }, [hero?.id]); // eslint-disable-line react-hooks/exhaustive-deps

  const play = (i: Instance, join?: string) => (running[i.id] !== undefined ? kill(i.id) : launch(i.id, offlineName, join));
  const byId = (id: string) => instances.find((i) => i.id === id);

  const modals = (
    <>
      {modal === "server" && <ServerPrepModal onClose={() => setModal(null)} />}
      {modal === "fps" && hero && <FpsPackModal instance={hero} onClose={() => setModal(null)} />}
    </>
  );
  const newItems = [
    { icon: Plus, title: tx("Yeni instance"), run: () => navigate("/library?new=1") },
    { icon: Server, title: tx("Sunucuya göre hazırla"), run: () => setModal("server") },
    { icon: Globe2, title: tx("Sunucu keşfet"), run: () => navigate("/servers") },
    ...(hero ? [{ icon: Gauge, title: tx("FPS paketi"), run: () => setModal("fps") }] : []),
    { icon: Compass, title: tx("Mod keşfet"), run: () => navigate(hero ? `/browse?instance=${encodeURIComponent(hero.id)}` : "/browse") },
    { icon: FolderInput, title: tx("Başka launcher'dan aktar"), run: () => useOnboarding.getState().openWizard() },
  ];

  // Liste gelmeden "hoş geldin" ekranı çıkmasın: yerinde bekleyen iskelet
  if (!hero && !loaded) return <HomeSkeleton />;
  if (!hero) {
    return (
      <div className="hx">
        <section className="hx-welcome ux-card">
          <Logo size={40} />
          <h1>{tx("West Client'a hoş geldin")}</h1>
          <p>{tx("Bir instance oluştur ya da başka bir launcher'daki paketlerini taşı. Her instance kendi modlarını, dünyalarını ve ayarlarını tutar.")}</p>
          <div className="row" style={{ gap: 8, justifyContent: "center" }}>
            <button className="btn btn-primary btn-lg" onClick={() => navigate("/library?new=1")}><Plus size={17} /> {tx("Instance oluştur")}</button>
            <button className="btn btn-ghost btn-lg" onClick={() => useOnboarding.getState().openWizard()}><FolderInput size={17} /> {tx("Aktar")}</button>
          </div>
        </section>
        {!hidden.includes("packs") && <PacksCard onHide={() => hide("packs")} />}
        {modals}
      </div>
    );
  }

  const heroRunning = running[hero.id] !== undefined;
  const heroLaunching = !!launching[hero.id];

  const updateAll = async () => {
    setUpdating("busy");
    try {
      const r = await api.updateContent(hero.id, updates);
      setUpdates((u) => u.filter((id) => !r.updated.includes(id)));
      setUpdating(r.failed.length ? tx("{0} mod güncellenemedi", r.failed.length) : "done");
    } catch (e) {
      setUpdating(errorText(e));
    }
  };

  const island = (k: Island): ReactNode => {
    switch (k) {
      case "worlds": return (
      <Card title={tx("Kaldığın dünyalar")} onHide={() => hide("worlds")} action={<button className="btn-link" onClick={() => navigate(`/instance/${hero.id}`, { state: { tab: "worlds" } })}>{tx("Tümü")} <ArrowRight size={13} /></button>}>
            {!summary ? <Rows n={3} /> : summary.worlds.length === 0 ? (
              <p className="hx-empty">{tx("Henüz dünya yok. Oyna'ya bas ve bir dünya oluştur; burada görünür.")}</p>
            ) : (
              <ul className="hx-list">
                {summary.worlds.map((w) => {
                  const inst = byId(w.instanceId);
                  const busy = !!launching[w.instanceId], on = running[w.instanceId] !== undefined;
                  return (
                    <li key={`${w.instanceId}/${w.folder}`} className="hx-row">
                      {w.icon ? <img className="hx-ico" src={w.icon} alt="" /> : <span className="hx-ico ph"><Globe2 size={16} /></span>}
                      <span className="hx-row-text">
                        <strong className="truncate">{w.folder}</strong>
                        <span className="truncate">{w.instanceName} · {ago(w.lastPlayed)}</span>
                      </span>
                      <button className="hx-go" disabled={!inst || busy || on} onClick={() => inst && void play(inst, `world:${w.folder}`)}>
                        {busy ? <Loader2 size={14} className="spin" /> : <Play size={13} fill="currentColor" />} <span>{tx("Gir")}</span>
                      </button>
                    </li>
                  );
                })}
              </ul>
            )}
          </Card>
      );
      case "servers":
        return <ServersCard servers={summary?.servers ?? null} running={running} launching={launching} onHide={() => hide("servers")} onJoin={(id, addr) => { const i = byId(id); if (i) void play(i, addr); }} onBrowse={() => navigate("/servers")} />;
      case "week": return <WeekCard week={summary?.week ?? null} onHide={() => hide("week")} />;
      case "perf": return <PerfMini instance={hero} onFix={() => setModal("fps")} onOpen={() => navigate(`/instance/${hero.id}`)} onHide={() => hide("perf")} />;
      case "news": return <NewsMini onOpen={() => navigate("/news")} onHide={() => hide("news")} />;
      case "shots": return <ShotsCard onOpen={() => navigate("/gallery")} onHide={() => hide("shots")} />;
      case "packs": return <PacksCard onHide={() => hide("packs")} />;
    }
  };

  return (
    <div className="hx">
      <header className="hx-head">
        <div>
          <span className="ux-eyebrow">{new Date().toLocaleDateString(getLang(), { weekday: "long", day: "numeric", month: "long" })}</span>
          <h1 className="ux-h1">{greet}</h1>
        </div>
        <div className="hx-tools">
          {editing ? (
            <>
              <span className="hx-tools-lab">{tx("Profil boyutu")}</span>
              <Seg value={layout.profile} onChange={setProfile} labels={PROFILE_LABEL} />
              <button className="btn btn-ghost btn-sm" onClick={reset}><RotateCcw size={13} /> {tx("Sıfırla")}</button>
              <button className="btn btn-primary btn-sm" onClick={() => setEditing(false)}><Check size={13} /> {tx("Bitti")}</button>
            </>
          ) : (
            <button className="btn btn-ghost btn-sm" onClick={() => setEditing(true)} title={tx("Adacıkların yerini, boyutunu ve profil resmini ayarla")}><LayoutDashboard size={13} /> {tx("Düzenle")}</button>
          )}
        </div>
      </header>

      <WrappedBanner />
      <JoinConsent />

      {/* ── Sahne: devam et ── */}
      <section className={clsx("hx-hero ux-card", heroRunning && "live")}>
        <InstanceBanner instance={hero} className="hx-hero-bg" wide />
        <div className="hx-hero-fade" />
        <div className="hx-hero-body">
          <button className="hx-hero-icon" onClick={() => navigate(`/instance/${hero.id}`)} aria-label={tx("{0} instance'ını aç", hero.name)}>
            <InstanceIcon instance={hero} size={PROFILE_PX[layout.profile]} />
          </button>
          <div className="hx-hero-text">
            <span className="hx-kicker"><i className="hx-dot" />{heroRunning ? tx("Şu an oynanıyor") : tx("Kaldığın yerden devam et")}</span>
            <h2 className="hx-title truncate">{hero.name}</h2>
            {phase ? <LaunchLine id={hero.id} /> : (
              <span className="hx-facts">
                <span>{LOADER_LABEL[hero.loader.kind]} {hero.mcVersion}</span>
                {modCount !== null && modCount > 0 && <span>{tx("{0} mod", modCount)}</span>}
                {hero.totalPlaySecs > 0 && <span>{tx("{0} oynandı", formatDuration(hero.totalPlaySecs))}</span>}
                {hero.lastPlayed && <span>{formatRelative(hero.lastPlayed)}</span>}
              </span>
            )}
          </div>
          <div className="hx-hero-actions">
            <NewMenu items={newItems} />
            <button className="hx-round" onClick={() => navigate(`/instance/${hero.id}`)} title={tx("Modlar ve ayarlar")} aria-label={tx("Modlar ve ayarlar")}><SlidersHorizontal size={18} /></button>
            <button className={clsx("hx-play", heroRunning && "stop")} disabled={heroLaunching} onClick={() => play(hero)}>
              {heroLaunching ? <Loader2 size={20} className="spin" /> : heroRunning ? <Square size={16} fill="currentColor" /> : <Play size={20} fill="currentColor" />}
              {heroLaunching ? tx("Hazırlanıyor…") : heroRunning ? tx("Durdur") : tx("Oyna")}
            </button>
          </div>
        </div>
      </section>

      {/* ── Mod güncellemeleri (yalnızca varsa) ── */}
      {(updates.length > 0 || updating !== "idle") && (
        <div className={clsx("hx-notice", updating === "done" && "ok")} role="status">
          <RefreshCw size={15} className={clsx(updating === "busy" && "spin")} />
          <span className="grow">
            {updating === "done" ? tx("Modlar güncellendi.") : updating === "busy" ? tx("Güncelleniyor…") : updating !== "idle" ? updating : tx("{0} için {1} mod güncellemesi var", hero.name, updates.length)}
          </span>
          {updates.length > 0 && updating !== "busy" && !heroRunning && <button className="btn btn-ghost btn-sm" onClick={() => void updateAll()}>{tx("Tümünü güncelle")}</button>}
          {updates.length > 0 && heroRunning && <span className="hx-muted">{tx("Oyun kapanınca güncelleyebilirsin")}</span>}
        </div>
      )}

      {/* ── Adacıklar: sıra, boyut ve gizleme "Düzenle" ile ayarlanır ── */}
      <div className="hx-grid">
        {layout.order.filter((k) => !hidden.includes(k)).map((k, i, vis) => (
          <div key={k} className={clsx("hx-isl", `sz-${sizeOf(k)}`, editing && "editing")}>
            {editing && (
              <div className="hx-isl-bar">
                <span className="hx-isl-ctl">
                  <button className="icon-btn" disabled={i === 0} onClick={() => move(k, -1)} title={tx("Öne al")} aria-label={tx("{0}: öne al", tx(ISLAND_LABEL[k]))}><ArrowLeft size={14} /></button>
                  <button className="icon-btn" disabled={i === vis.length - 1} onClick={() => move(k, 1)} title={tx("Sona al")} aria-label={tx("{0}: sona al", tx(ISLAND_LABEL[k]))}><ArrowRight size={14} /></button>
                  <Seg value={sizeOf(k)} onChange={(v) => setSize(k, v)} labels={SIZE_LABEL} />
                  <button className="icon-btn" onClick={() => hide(k)} title={tx("Ana sayfada gizle")} aria-label={tx("{0}: gizle", tx(ISLAND_LABEL[k]))}><EyeOff size={14} /></button>
                </span>
              </div>
            )}
            {island(k)}
          </div>
        ))}
      </div>
      {hidden.length > 0 && (
        <p className="hx-hidden">
          <EyeOff size={13} /> {tx("Gizli: {0}", hidden.map((k) => tx(ISLAND_LABEL[k])).join(", "))}
          {editing && hidden.map((k) => <button key={k} className="btn-link" onClick={() => show(k)}><Eye size={13} /> {tx(ISLAND_LABEL[k])}</button>)}
          {!editing && <button className="btn-link" onClick={showAll}><Eye size={13} /> {tx("Hepsini göster")}</button>}
        </p>
      )}
      {modals}
    </div>
  );
}

/** Günün saatine göre karşılama: "İyi akşamlar, Ashi" */
function useGreeting(): string {
  const name = useAccounts((s) => s.accounts.find((a) => a.active)?.username) ?? useSettings.getState().offlineName;
  const h = new Date().getHours();
  if (h >= 5 && h < 12) return tx("Günaydın, {0}", name);
  if (h >= 12 && h < 18) return tx("İyi günler, {0}", name);
  if (h >= 18 && h < 23) return tx("İyi akşamlar, {0}", name);
  return tx("İyi geceler, {0}", name);
}

// ───────── Parçalar ─────────

function Card({ title, action, onHide, className, children }: { title: string; action?: ReactNode; onHide?: () => void; className?: string; children: ReactNode }) {
  return (
    <section className={clsx("hx-card ux-card", className)}>
      <header className="hx-card-head">
        <h3>{title}</h3>
        <span className="hx-card-acts">
          {action}
          {onHide && <button className="hx-hide" onClick={onHide} title={tx("Ana sayfada gizle")} aria-label={tx("{0}: gizle", title)}><EyeOff size={13} /></button>}
        </span>
      </header>
      {children}
    </section>
  );
}

function Seg({ value, onChange, labels }: { value: Size; onChange: (v: Size) => void; labels: Record<Size, string> }) {
  return (
    <span className="ux-seg" role="group">
      {(["s", "m", "l"] as Size[]).map((v) => (
        <button key={v} className={clsx(value === v && "active")} aria-pressed={value === v} onClick={() => onChange(v)}>{tx(labels[v])}</button>
      ))}
    </span>
  );
}

function HomeSkeleton() {
  return (
    <div className="hx" aria-busy>
      <section className="hx-hero ux-card skel">
        <div className="hx-hero-body">
          <Sk w={84} h={84} r={22} />
          <div className="hx-hero-text"><Sk w={150} h={11} /><Sk w={280} h={30} /><Sk w={220} h={12} /></div>
          <Sk w={140} h={52} r={999} />
        </div>
      </section>
      <div className="hx-grid">
        {[0, 1].map((i) => <div key={i} className="hx-isl sz-m"><div className="hx-card ux-card skel"><Sk w={130} h={14} /><SkRows n={3} h={52} /></div></div>)}
      </div>
    </div>
  );
}

function Rows({ n }: { n: number }) {
  return <div className="hx-skel">{Array.from({ length: n }, (_, i) => <i key={i} />)}</div>;
}

function NewMenu({ items }: { items: { icon: typeof Play; title: string; run: () => void }[] }) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const close = (e: MouseEvent | KeyboardEvent) => {
      if (e instanceof KeyboardEvent ? e.key === "Escape" : !ref.current?.contains(e.target as Node)) setOpen(false);
    };
    window.addEventListener("mousedown", close);
    window.addEventListener("keydown", close);
    return () => {
      window.removeEventListener("mousedown", close);
      window.removeEventListener("keydown", close);
    };
  }, [open]);
  return (
    <div className="hx-new" ref={ref}>
      <button className="hx-round" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)} title={tx("Yeni…")} aria-label={tx("Yeni…")}>
        <Plus size={18} />
      </button>
      {open && (
        <div className="hx-menu" role="menu">
          {items.map((it) => (
            <button key={it.title} role="menuitem" onClick={() => { setOpen(false); it.run(); }}>
              <it.icon size={16} /> {it.title}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

const pingTone = (ms: number) => (ms < 80 ? "good" : ms < 180 ? "ok" : "bad");

function ServersCard({ servers, running, launching, onJoin, onBrowse, onHide }: {
  servers: HomeSummary["servers"] | null;
  running: Record<string, unknown>;
  launching: Record<string, boolean>;
  onJoin: (instanceId: string, address: string) => void;
  onBrowse: () => void;
  onHide: () => void;
}) {
  const [probe, setProbe] = useState<Record<string, ServerProbe | "down">>({});
  useEffect(() => {
    if (!servers || !isTauri()) return;
    for (const s of servers) {
      void api.serverProbe(s.address).then((p) => setProbe((o) => ({ ...o, [s.address]: p }))).catch(() => setProbe((o) => ({ ...o, [s.address]: "down" })));
    }
  }, [servers]);
  return (
    <Card title={tx("Sunucuların")} onHide={onHide} action={<button className="btn-link" onClick={onBrowse}>{tx("Keşfet")} <ArrowRight size={13} /></button>}>
      {!servers ? <Rows n={3} /> : servers.length === 0 ? (
        <p className="hx-empty">{tx("Kayıtlı sunucu yok. Sunucular sayfasından birine bağlan; burada canlı durumunu görürsün.")}</p>
      ) : (
        <ul className="hx-list">
          {servers.map((s) => {
            const p = probe[s.address];
            const busy = !!launching[s.instanceId], on = running[s.instanceId] !== undefined;
            return (
              <li key={s.address} className="hx-row">
                {(p && p !== "down" && p.favicon) || s.icon ? <img className="hx-ico px" src={(p && p !== "down" && p.favicon) || s.icon!} alt="" /> : <span className="hx-ico ph"><Server size={16} /></span>}
                <span className="hx-row-text">
                  <strong className="truncate">{s.name || s.address}</strong>
                  <span className="hx-srv-meta">
                    {p === undefined ? <span className="hx-muted">{tx("Yoklanıyor…")}</span>
                      : p === "down" ? <span className="hx-off"><WifiOff size={12} /> {tx("Yanıt vermiyor")}</span>
                      : <>
                          <span className="hx-on">{tx("{0} oyuncu", p.online.toLocaleString(getLang()))}</span>
                          <span className={clsx("hx-ping", pingTone(p.pingMs))}><Wifi size={12} /> {p.pingMs} ms</span>
                        </>}
                    <span className="truncate hx-muted">{s.instanceName}</span>
                  </span>
                </span>
                <button className="icon-btn" title={tx("Masaüstüne kısayol")} aria-label={tx("Masaüstüne kısayol")} onClick={() => void api.createShortcut(s.instanceId, s.address).then((f) => useContent.getState().notify(tx("Kısayol masaüstüne eklendi: {0}", f.split(/[\\/]/).pop() ?? f))).catch((e) => useContent.getState().notify(errorText(e), "error"))}><MonitorUp size={14} /></button>
                <button className="hx-go" aria-label={tx("Katıl")} title={tx("Katıl")} disabled={busy || on || p === "down"} onClick={() => onJoin(s.instanceId, s.address)}>
                  {busy ? <Loader2 size={14} className="spin" /> : <Play size={13} fill="currentColor" />} <span>{tx("Katıl")}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}

function WeekCard({ week, onHide }: { week: HomeSummary["week"] | null; onHide: () => void }) {
  const max = Math.max(1, ...(week?.days ?? []));
  const labels = useMemo(() => {
    const out: string[] = [];
    for (let i = 6; i >= 0; i--) out.push(new Date(Date.now() - i * 86400e3).toLocaleDateString(getLang(), { weekday: "short" }));
    return out;
  }, []);
  return (
    <Card title={tx("Bu hafta")} onHide={onHide} className="hx-week" action={<button className="btn-link" onClick={useWrapped.getState().show}>{tx("Yılın özeti")} <ArrowRight size={13} /></button>}>
      <div className="hx-big">{week ? (week.total > 0 ? formatDuration(week.total) : tx("Henüz oynamadın")) : "…"}</div>
      <span className="hx-sub">{week?.topInstance ? tx("En çok: {0}", week.topInstance) : tx("Son 7 gün")}</span>
      <div className="hx-bars" aria-hidden>
        {labels.map((l, i) => (
          <span key={i} className={clsx(i === 6 && "today")}>
            <i style={{ height: Math.max(6, Math.round(((week?.days[i] ?? 0) / max) * 56)) }} className={clsx((week?.days[i] ?? 0) === 0 && "zero")} />
            <em>{l}</em>
          </span>
        ))}
      </div>
    </Card>
  );
}

function PerfMini({ instance, onFix, onOpen, onHide }: { instance: Instance; onFix: () => void; onOpen: () => void; onHide: () => void }) {
  const [rep, setRep] = useState<PerfReport | null>(null);
  useEffect(() => {
    if (isTauri()) void api.perfReport(instance.id).then(setRep).catch(() => setRep({ sessions: [], findings: [] }));
  }, [instance.id]);
  const last = rep?.sessions[rep.sessions.length - 1];
  const issue = rep?.findings.find((f) => f.tone !== "ok");
  return (
    <Card title={tx("Son oturum")} onHide={onHide} action={<button className="btn-link" onClick={onOpen}>{tx("Ayrıntı")} <ArrowRight size={13} /></button>}>
      {!rep ? <Rows n={2} /> : !last ? (
        <p className="hx-empty">{tx("Bir oyun oturumundan sonra FPS ve takılmalar burada görünür.")}</p>
      ) : (
        <>
          <div className="hx-perf">
            <span><b>{Math.round(last.fpsAvg)}</b><em>{tx("ort. FPS")}</em></span>
            <span><b>{Math.round(last.fpsLow1)}</b><em>{tx("en kötü %1")}</em></span>
            <span><b>{last.stutters}</b><em>{tx("takılma")}</em></span>
          </div>
          {issue ? (
            <div className={clsx("hx-issue", issue.tone)}>
              <span className="grow">{issue.title}</span>
              {issue.action === "fps-pack" && <button className="btn btn-ghost btn-sm" onClick={onFix}>{tx("Düzelt")}</button>}
              {issue.action && issue.action !== "fps-pack" && <button className="btn btn-ghost btn-sm" onClick={onOpen}>{tx("Düzelt")}</button>}
            </div>
          ) : <span className="hx-sub">{tx("Sorun görünmüyor")}</span>}
        </>
      )}
    </Card>
  );
}

function NewsMini({ onOpen, onHide }: { onOpen: () => void; onHide: () => void }) {
  const [n, setN] = useState<PatchNote | null | undefined>(undefined);
  useEffect(() => {
    if (isTauri()) void api.newsPatchNotes().then((l) => setN(l[0] ?? null)).catch(() => setN(null));
  }, []);
  return (
    <Card title={tx("Minecraft'ta yeni")} onHide={onHide}>
      {n === undefined ? <Rows n={2} /> : !n ? <p className="hx-empty">{tx("Haberler şu an alınamadı.")}</p> : (
        <button className="hx-news" onClick={onOpen}>
          {n.image ? <img src={n.image} alt="" loading="lazy" /> : <span className="hx-news-ph" />}
          <span className="hx-row-text">
            <span className="hx-news-kind">{n.kind === "snapshot" ? tx("Snapshot") : tx("Sürüm")} {n.version}</span>
            <strong className="clamp-2">{n.title}</strong>
          </span>
        </button>
      )}
    </Card>
  );
}

function ShotsCard({ onOpen, onHide }: { onOpen: () => void; onHide: () => void }) {
  const [shots, setShots] = useState<Screenshot[] | null>(null);
  useEffect(() => {
    if (!isTauri()) return;
    let off: (() => void) | undefined;
    let dead = false;
    void api.listScreenshots(null).then((s) => {
      const top = s.slice(0, 8);
      setShots(top);
      // Küçük resmi olmayanları üret; hazır oldukça karolara yansıt (Galeri de böyle yapar)
      const missing = top.filter((x) => !x.thumb).map((x) => x.path);
      if (missing.length) void api.generateThumbs(missing);
    }).catch(() => setShots([]));
    void events.onThumb(({ path, thumb }) => setShots((cur) => cur && cur.map((x) => (x.path === path ? { ...x, thumb } : x)))).then((u) => { if (dead) u(); else off = u; });
    return () => { dead = true; off?.(); };
  }, []);
  return (
    <Card title={tx("Son ekran görüntüleri")} onHide={onHide} className="hx-shots-card" action={<button className="btn-link" onClick={onOpen}>{tx("Galeri")} <ArrowRight size={13} /></button>}>
      {!shots ? <Rows n={1} /> : shots.length === 0 ? (
        <p className="hx-empty">{tx("Oyunda F2'ye bas; çektiğin görüntüler burada belirir.")}</p>
      ) : (
        <div className="hx-shots">
          {shots.map((s) => (
            <button key={s.path} onClick={onOpen} title={`${s.instanceName} · ${s.file}`}>
              {s.thumb ? <img src={fileSrc(s.thumb)} alt="" loading="lazy" decoding="async" /> : <span className="hx-news-ph" />}
            </button>
          ))}
        </div>
      )}
    </Card>
  );
}

let packCache: ContentHit[] | null = null;

function PacksCard({ onHide }: { onHide: () => void }) {
  const [packs, setPacks] = useState<ContentHit[] | null>(packCache);
  const { install, installing } = useContent();
  useEffect(() => {
    if (packCache || !isTauri()) return;
    void api.searchContent({ query: "", kind: "modpack", sort: "follows", limit: 3, sources: ["modrinth"] })
      .then((r) => { packCache = r.hits.slice(0, 3); setPacks(packCache); })
      .catch(() => setPacks([]));
  }, []);
  return (
    <Card title={tx("Öne çıkan modpack'ler")} onHide={onHide} className="hx-packs-card">
      {!packs ? <Rows n={3} /> : packs.length === 0 ? <p className="hx-empty">{tx("Modpack'ler şu an alınamadı.")}</p> : (
        <ul className="hx-list">
          {packs.map((h) => {
            const busy = !!installing[`${h.source}:${h.id}`];
            return (
              <li key={h.id} className="hx-row">
                {h.icon ? <img className="hx-ico" src={h.icon} alt="" loading="lazy" /> : <span className="hx-ico ph"><Compass size={16} /></span>}
                <span className="hx-row-text">
                  <strong className="truncate">{h.title}</strong>
                  <span className="truncate">{tx("{0} indirme", formatCount(h.downloads))} · {h.description}</span>
                </span>
                <button className="hx-go" disabled={busy} onClick={() => void install(h, null)}>
                  {busy ? <Loader2 size={14} className="spin" /> : <Download size={14} />} <span>{tx("Kur")}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}

/** "Birlikte oyna" mod listesini ve sunucu adresini paylaşır; bir kez sorulur, izin verilmeden çalışmaz */
function JoinConsent() {
  const { settings, loaded, update } = useSettings();
  if (!loaded || !settings.onboardingDone || !settings.discordRpc || settings.discordJoinAsked) return null;
  const answer = (discordJoin: boolean) => void update({ discordJoin, discordJoinAsked: true });
  return (
    <section className="join-ask">
      <div className="grow">
        <b>{tx("Arkadaşların Discord'dan tek tıkla katılsın mı?")}</b>
        <p>{tx("Oynarken paketinin mod listesi ve sunucu adresi 7 günlük bir davetle paylaşılır. Ayarlar'dan istediğin an kapatırsın.")}</p>
      </div>
      <button className="btn btn-ghost" onClick={() => answer(false)}>{tx("Hayır")}</button>
      <button className="btn btn-primary" onClick={() => answer(true)}>{tx("İzin ver")}</button>
    </section>
  );
}
