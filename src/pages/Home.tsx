import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { convertFileSrc } from "@tauri-apps/api/core";
import {
  ArrowRight, Compass, Download, Eye, EyeOff, FolderInput, Gauge, Globe2, Loader2, Play, Plus, RefreshCw, Server, Square, Wifi, WifiOff,
} from "lucide-react";
import clsx from "clsx";
import { useInstances } from "@/stores/instances";
import { useSettings } from "@/stores/settings";
import { useOnboarding } from "@/stores/onboarding";
import { useContent } from "@/stores/content";
import { InstanceBanner } from "@/components/InstanceBanner";
import { Logo } from "@/components/Logo";
import { ServerPrepModal } from "@/components/features/ServerPrepModal";
import { FpsPackModal } from "@/components/features/FpsPackModal";
import { api, isTauri } from "@/lib/ipc";
import type { ContentHit, HomeSummary, Instance, PatchNote, PerfReport, Screenshot, ServerProbe } from "@/lib/types";
import { LOADER_LABEL, errorText, formatCount, formatDuration, formatRelative } from "@/lib/format";
import { getLang, tx } from "@/lib/i18n";

/**
 * Ana sayfa: üstte kısa "Oyna" şeridi, altında iki sütun (kaldığın dünyalar · sunucuların, ikisinden de
 * doğrudan girilir), mod güncellemesi varsa tek satır uyarı; en altta gizlenebilen ikincil kartlar
 * (bu hafta, son oturum, haber, ekran görüntüleri, öne çıkan modpack'ler).
 */

type Extra = "week" | "perf" | "news" | "shots" | "packs";
const EXTRA_LABEL: Record<Extra, string> = { week: "Bu hafta", perf: "Son oturum", news: "Minecraft'ta yeni", shots: "Son ekran görüntüleri", packs: "Öne çıkan modpack'ler" };
const HIDDEN_KEY = "west.home.hidden";

function useHidden() {
  const [hidden, setHidden] = useState<Extra[]>(() => {
    try {
      return JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "[]");
    } catch {
      return [];
    }
  });
  const save = (v: Extra[]) => {
    setHidden(v);
    try {
      localStorage.setItem(HIDDEN_KEY, JSON.stringify(v));
    } catch {
      /* gizli pencere vb. */
    }
  };
  return { hidden, hide: (k: Extra) => save([...hidden, k]), showAll: () => save([]) };
}

const fileSrc = (p: string) => (isTauri() ? convertFileSrc(p) : p);
const ago = (unixSecs: number) => formatRelative(new Date(unixSecs * 1000).toISOString());

export function HomePage() {
  const navigate = useNavigate();
  const { instances, running, launching, launch, kill } = useInstances();
  const offlineName = useSettings((s) => s.offlineName);
  const playable = useMemo(
    () => instances.filter((i) => !i.isTemplate).sort((a, b) => (b.lastPlayed ?? "").localeCompare(a.lastPlayed ?? "")),
    [instances],
  );
  const hero = playable[0];
  const [modal, setModal] = useState<null | "server" | "fps">(null);
  const [summary, setSummary] = useState<HomeSummary | null>(null);
  const [modCount, setModCount] = useState<number | null>(null);
  const [updates, setUpdates] = useState<string[]>([]);
  const [updating, setUpdating] = useState<"idle" | "busy" | "done" | string>("idle");
  const { hidden, hide, showAll } = useHidden();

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

  if (!hero) {
    return (
      <div className="page hm">
        <section className="hm-welcome">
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
  const extras = (["week", "perf", "news", "shots", "packs"] as Extra[]).filter((k) => !hidden.includes(k));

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

  return (
    <div className="page hm">
      {/* ── Oyna şeridi ── */}
      <section className={clsx("hm-strip", heroRunning && "live")}>
        <button className="hm-strip-cover" onClick={() => navigate(`/instance/${hero.id}`)} aria-label={tx("{0} instance'ını aç", hero.name)}>
          <InstanceBanner instance={hero} className="rota-cover-img" />
        </button>
        <div className="hm-strip-text">
          <span className="hm-kicker">{heroRunning ? tx("Şu an oynanıyor") : tx("Kaldığın yerden devam et")}</span>
          <h1 className="truncate">{hero.name}</h1>
          <span className="hm-facts">
            {LOADER_LABEL[hero.loader.kind]} {hero.mcVersion}
            {modCount !== null && modCount > 0 && <> · {tx("{0} mod", modCount)}</>}
            {hero.totalPlaySecs > 0 && <> · {tx("{0} oynandı", formatDuration(hero.totalPlaySecs))}</>}
            {hero.lastPlayed && <> · {formatRelative(hero.lastPlayed)}</>}
          </span>
        </div>
        <div className="hm-strip-actions">
          <NewMenu items={newItems} />
          <button className="btn btn-ghost" onClick={() => navigate(`/instance/${hero.id}`)}>{tx("Modlar ve ayarlar")}</button>
          <button className={clsx("btn hm-play", heroRunning ? "btn-danger" : "btn-primary")} disabled={heroLaunching} onClick={() => play(hero)}>
            {heroLaunching ? <Loader2 size={17} className="spin" /> : heroRunning ? <Square size={14} fill="currentColor" /> : <Play size={17} fill="currentColor" />}
            {heroLaunching ? tx("Hazırlanıyor…") : heroRunning ? tx("Durdur") : tx("Oyna")}
          </button>
        </div>
      </section>

      {/* ── Mod güncellemeleri (yalnızca varsa) ── */}
      {(updates.length > 0 || updating !== "idle") && (
        <div className={clsx("hm-notice", updating === "done" && "ok")} role="status">
          <RefreshCw size={15} className={clsx(updating === "busy" && "spin")} />
          <span className="grow">
            {updating === "done" ? tx("Modlar güncellendi.") : updating === "busy" ? tx("Güncelleniyor…") : updating !== "idle" ? updating : tx("{0} için {1} mod güncellemesi var", hero.name, updates.length)}
          </span>
          {updates.length > 0 && updating !== "busy" && !heroRunning && <button className="btn btn-ghost btn-sm" onClick={() => void updateAll()}>{tx("Tümünü güncelle")}</button>}
          {updates.length > 0 && heroRunning && <span className="hm-muted">{tx("Oyun kapanınca güncelleyebilirsin")}</span>}
        </div>
      )}

      {/* ── Doğrudan gir: dünyalar · sunucular ── */}
      <div className="hm-cols">
        <Card title={tx("Kaldığın dünyalar")} action={<button className="btn-link" onClick={() => navigate(`/instance/${hero.id}`, { state: { tab: "worlds" } })}>{tx("Tümü")} <ArrowRight size={13} /></button>}>
          {!summary ? <Rows n={3} /> : summary.worlds.length === 0 ? (
            <p className="hm-empty">{tx("Henüz dünya yok. Oyna'ya bas ve bir dünya oluştur; burada görünür.")}</p>
          ) : (
            <ul className="hm-list">
              {summary.worlds.map((w) => {
                const inst = byId(w.instanceId);
                const busy = !!launching[w.instanceId], on = running[w.instanceId] !== undefined;
                return (
                  <li key={`${w.instanceId}/${w.folder}`} className="hm-row">
                    {w.icon ? <img className="hm-ico" src={w.icon} alt="" /> : <span className="hm-ico ph"><Globe2 size={15} /></span>}
                    <span className="hm-row-text">
                      <strong className="truncate">{w.folder}</strong>
                      <span className="truncate">{w.instanceName} · {ago(w.lastPlayed)}</span>
                    </span>
                    <button className="btn btn-ghost btn-sm hm-go" disabled={!inst || busy || on} onClick={() => inst && void play(inst, `world:${w.folder}`)}>
                      {busy ? <Loader2 size={13} className="spin" /> : <Play size={12} fill="currentColor" />} {tx("Gir")}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </Card>
        <ServersCard servers={summary?.servers ?? null} running={running} launching={launching} onJoin={(id, addr) => { const i = byId(id); if (i) void play(i, addr); }} onBrowse={() => navigate("/servers")} />
      </div>

      {/* ── İkincil kartlar ── */}
      {extras.length > 0 && (
        <div className="hm-extras">
          {extras.includes("week") && <WeekCard week={summary?.week ?? null} onHide={() => hide("week")} />}
          {extras.includes("perf") && <PerfMini instance={hero} onFix={() => setModal("fps")} onOpen={() => navigate(`/instance/${hero.id}`)} onHide={() => hide("perf")} />}
          {extras.includes("news") && <NewsMini onOpen={() => navigate("/news")} onHide={() => hide("news")} />}
          {extras.includes("shots") && <ShotsCard onOpen={() => navigate("/gallery")} onHide={() => hide("shots")} />}
          {extras.includes("packs") && <PacksCard onHide={() => hide("packs")} />}
        </div>
      )}
      {hidden.length > 0 && (
        <p className="hm-hidden">
          <EyeOff size={13} /> {tx("Gizli: {0}", hidden.map((k) => tx(EXTRA_LABEL[k])).join(", "))}
          <button className="btn-link" onClick={showAll}><Eye size={13} /> {tx("Hepsini göster")}</button>
        </p>
      )}
      {modals}
    </div>
  );
}

// ───────── Parçalar ─────────

function Card({ title, action, onHide, className, children }: { title: string; action?: ReactNode; onHide?: () => void; className?: string; children: ReactNode }) {
  return (
    <section className={clsx("hm-card", className)}>
      <header className="hm-card-head">
        <h2>{title}</h2>
        <span className="hm-card-acts">
          {action}
          {onHide && <button className="hm-hide" onClick={onHide} title={tx("Ana sayfada gizle")} aria-label={tx("{0}: gizle", title)}><EyeOff size={13} /></button>}
        </span>
      </header>
      {children}
    </section>
  );
}

function Rows({ n }: { n: number }) {
  return <div className="hm-skel">{Array.from({ length: n }, (_, i) => <i key={i} />)}</div>;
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
    <div className="hm-new" ref={ref}>
      <button className="btn btn-ghost hm-new-btn" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)} title={tx("Yeni…")}>
        <Plus size={16} /> {tx("Yeni")}
      </button>
      {open && (
        <div className="hm-menu" role="menu">
          {items.map((it) => (
            <button key={it.title} role="menuitem" onClick={() => { setOpen(false); it.run(); }}>
              <it.icon size={15} /> {it.title}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

const pingTone = (ms: number) => (ms < 80 ? "good" : ms < 180 ? "ok" : "bad");

function ServersCard({ servers, running, launching, onJoin, onBrowse }: {
  servers: HomeSummary["servers"] | null;
  running: Record<string, unknown>;
  launching: Record<string, boolean>;
  onJoin: (instanceId: string, address: string) => void;
  onBrowse: () => void;
}) {
  const [probe, setProbe] = useState<Record<string, ServerProbe | "down">>({});
  useEffect(() => {
    if (!servers || !isTauri()) return;
    for (const s of servers) {
      void api.serverProbe(s.address).then((p) => setProbe((o) => ({ ...o, [s.address]: p }))).catch(() => setProbe((o) => ({ ...o, [s.address]: "down" })));
    }
  }, [servers]);
  return (
    <Card title={tx("Sunucuların")} action={<button className="btn-link" onClick={onBrowse}>{tx("Keşfet")} <ArrowRight size={13} /></button>}>
      {!servers ? <Rows n={3} /> : servers.length === 0 ? (
        <p className="hm-empty">{tx("Kayıtlı sunucu yok. Sunucular sayfasından birine bağlan; burada canlı durumunu görürsün.")}</p>
      ) : (
        <ul className="hm-list">
          {servers.map((s) => {
            const p = probe[s.address];
            const busy = !!launching[s.instanceId], on = running[s.instanceId] !== undefined;
            return (
              <li key={s.address} className="hm-row">
                {(p && p !== "down" && p.favicon) || s.icon ? <img className="hm-ico px" src={(p && p !== "down" && p.favicon) || s.icon!} alt="" /> : <span className="hm-ico ph"><Server size={15} /></span>}
                <span className="hm-row-text">
                  <strong className="truncate">{s.name || s.address}</strong>
                  <span className="hm-srv-meta">
                    {p === undefined ? <span className="hm-muted">{tx("Yoklanıyor…")}</span>
                      : p === "down" ? <span className="hm-off"><WifiOff size={12} /> {tx("Yanıt vermiyor")}</span>
                      : <>
                          <span className="hm-on">{tx("{0} oyuncu", p.online.toLocaleString(getLang()))}</span>
                          <span className={clsx("hm-ping", pingTone(p.pingMs))}><Wifi size={12} /> {p.pingMs} ms</span>
                        </>}
                    <span className="truncate hm-muted">{s.instanceName}</span>
                  </span>
                </span>
                <button className="btn btn-ghost btn-sm hm-go" disabled={busy || on || p === "down"} onClick={() => onJoin(s.instanceId, s.address)}>
                  {busy ? <Loader2 size={13} className="spin" /> : <Play size={12} fill="currentColor" />} {tx("Katıl")}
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
    <Card title={tx("Bu hafta")} onHide={onHide} className="hm-week">
      <div className="hm-big">{week ? (week.total > 0 ? formatDuration(week.total) : tx("Henüz oynamadın")) : "…"}</div>
      <span className="hm-sub">{week?.topInstance ? tx("En çok: {0}", week.topInstance) : tx("Son 7 gün")}</span>
      <div className="hm-bars" aria-hidden>
        {labels.map((l, i) => (
          <span key={i} className={clsx(i === 6 && "today")}>
            <i style={{ height: Math.max(3, Math.round(((week?.days[i] ?? 0) / max) * 52)) }} className={clsx((week?.days[i] ?? 0) === 0 && "zero")} />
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
        <p className="hm-empty">{tx("Bir oyun oturumundan sonra FPS ve takılmalar burada görünür.")}</p>
      ) : (
        <>
          <div className="hm-perf">
            <span><b>{Math.round(last.fpsAvg)}</b><em>{tx("ort. FPS")}</em></span>
            <span><b>{Math.round(last.fpsLow1)}</b><em>{tx("en kötü %1")}</em></span>
            <span><b>{last.stutters}</b><em>{tx("takılma")}</em></span>
          </div>
          {issue ? (
            <div className={clsx("hm-issue", issue.tone)}>
              <span className="grow">{issue.title}</span>
              {issue.action === "fps-pack" && <button className="btn btn-ghost btn-sm" onClick={onFix}>{tx("Düzelt")}</button>}
              {issue.action && issue.action !== "fps-pack" && <button className="btn btn-ghost btn-sm" onClick={onOpen}>{tx("Düzelt")}</button>}
            </div>
          ) : <span className="hm-sub">{tx("Sorun görünmüyor")}</span>}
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
      {n === undefined ? <Rows n={2} /> : !n ? <p className="hm-empty">{tx("Haberler şu an alınamadı.")}</p> : (
        <button className="hm-news" onClick={onOpen}>
          {n.image ? <img src={n.image} alt="" loading="lazy" /> : <span className="hm-news-ph" />}
          <span className="hm-row-text">
            <span>{n.kind === "snapshot" ? tx("Snapshot") : tx("Sürüm")} {n.version}</span>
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
    if (isTauri()) void api.listScreenshots(null).then((s) => setShots(s.slice(0, 8))).catch(() => setShots([]));
  }, []);
  return (
    <Card title={tx("Son ekran görüntüleri")} onHide={onHide} className="hm-shots-card" action={<button className="btn-link" onClick={onOpen}>{tx("Galeri")} <ArrowRight size={13} /></button>}>
      {!shots ? <Rows n={1} /> : shots.length === 0 ? (
        <p className="hm-empty">{tx("Oyunda F2'ye bas; çektiğin görüntüler burada belirir.")}</p>
      ) : (
        <div className="hm-shots">
          {shots.map((s) => (
            <button key={s.path} onClick={onOpen} title={`${s.instanceName} · ${s.file}`}>
              {s.thumb ? <img src={fileSrc(s.thumb)} alt="" loading="lazy" decoding="async" /> : <span className="hm-news-ph" />}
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
    <Card title={tx("Öne çıkan modpack'ler")} onHide={onHide} className="hm-packs-card">
      {!packs ? <Rows n={3} /> : packs.length === 0 ? <p className="hm-empty">{tx("Modpack'ler şu an alınamadı.")}</p> : (
        <ul className="hm-list">
          {packs.map((h) => {
            const busy = !!installing[`${h.source}:${h.id}`];
            return (
              <li key={h.id} className="hm-row">
                {h.icon ? <img className="hm-ico" src={h.icon} alt="" loading="lazy" /> : <span className="hm-ico ph"><Compass size={15} /></span>}
                <span className="hm-row-text">
                  <strong className="truncate">{h.title}</strong>
                  <span className="truncate">{tx("{0} indirme", formatCount(h.downloads))} · {h.description}</span>
                </span>
                <button className="btn btn-ghost btn-sm hm-go" disabled={busy} onClick={() => void install(h, null)}>
                  {busy ? <Loader2 size={13} className="spin" /> : <Download size={13} />} {tx("Kur")}
                </button>
              </li>
            );
          })}
        </ul>
      )}
    </Card>
  );
}
