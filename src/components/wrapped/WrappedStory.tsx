import { Suspense, lazy, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { motion } from "framer-motion";
import clsx from "clsx";
import { ChevronLeft, ChevronRight, Copy, Download, Loader2, Pause, Play, X } from "lucide-react";
import { save as saveDialog } from "@tauri-apps/plugin-dialog";
import { DISC, LOOKS, RIDGES, rand, type Phase } from "@/components/Sky";
import { InstanceIcon } from "@/components/InstanceIcon";
import { useAccounts } from "@/stores/accounts";
import { useAshi } from "@/stores/ashi";
import { useInstances } from "@/stores/instances";
import { useSettings } from "@/stores/settings";
import { useWrapped } from "@/stores/wrapped";
import { api } from "@/lib/ipc";
import type { Wrapped } from "@/lib/types";
import { errorText, formatDuration } from "@/lib/format";
import { getLang, locale, tx } from "@/lib/i18n";
import { MIN_TOTAL, PERSONA, calendar, distanceAs, hourMood, hoursOf, num, peakHour, persona } from "./facts";
import { drawCard, toBase64 } from "./card";

const SkinPreview3D = lazy(() => import("@/components/SkinPreview3D"));

/**
 * Yılın özeti: bütün yıl tek bir gün gibi anlatılır. Şafakta başlar, güneş yol boyunca ilerler, madene inilir,
 * gece olur ve yeni şafakta paylaşım kartı çıkar. Verisi olmayan sahne hiç gösterilmez.
 */

const SECONDS = 9;

interface Scene {
  id: string;
  phase: Phase;
  /** Güneş ya da ayın yeri (yüzde) */
  sun: [number, number];
  cave?: boolean;
  body: ReactNode;
}

/** Sahne açılınca sıfırdan sayar */
function Count({ to, digits = 0 }: { to: number; digits?: number }) {
  const still = useSettings((s) => s.settings.theme.reduceMotion);
  const [v, setV] = useState(still ? to : 0);
  useEffect(() => {
    if (still) return setV(to);
    const start = performance.now() + 350;
    let raf = 0;
    const step = (now: number) => {
      const t = Math.min(1, Math.max(0, (now - start) / 1500));
      setV(to * (1 - Math.pow(1 - t, 4)));
      if (t < 1) raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [to, still]);
  return <>{num(digits ? v : Math.round(v), digits)}</>;
}

const rise = (i: number) => ({ initial: { opacity: 0, y: 26 }, animate: { opacity: 1, y: 0 }, transition: { delay: 0.25 + i * 0.09, duration: 0.6, ease: [0.22, 1, 0.36, 1] as const } });

function Head({ kicker, children, note }: { kicker: string; children: ReactNode; note?: ReactNode }) {
  return (
    <header className="wr-head">
      <motion.p className="wr-kicker" {...rise(0)}>{kicker}</motion.p>
      <motion.h2 className="wr-title" {...rise(1)}>{children}</motion.h2>
      {note && <motion.p className="wr-note" {...rise(2)}>{note}</motion.p>}
    </header>
  );
}

function Bars({ items, unit }: { items: { id: string; name: string; count: number; icon?: ReactNode }[]; unit: (n: number) => string }) {
  const max = Math.max(...items.map((i) => i.count));
  return (
    <ol className="wr-bars">
      {items.map((it, i) => (
        <motion.li key={it.id} {...rise(3 + i)}>
          <span className="wr-bar-ico">{it.icon ?? i + 1}</span>
          <span className="wr-bar-text"><b className="truncate">{it.name}</b><em>{unit(it.count)}</em></span>
          <i className="wr-bar"><motion.i initial={{ scaleX: 0 }} animate={{ scaleX: it.count / max }} transition={{ delay: 0.5 + i * 0.09, duration: 0.9, ease: [0.22, 1, 0.36, 1] }} /></i>
        </motion.li>
      ))}
    </ol>
  );
}

function Backdrop({ scene }: { scene: Scene }) {
  const stars = useMemo(() => {
    const r = rand(4242);
    return Array.from({ length: 90 }, (_, i) => <i key={i} className="sk-star" style={{ left: `${r() * 100}%`, top: `${r() * 62}%`, width: r() < 0.15 ? 3 : 2, height: r() < 0.15 ? 3 : 2 }} />);
  }, []);
  const rock = useMemo(() => {
    const r = rand(77);
    const tone = ["#17142f", "#1b1738", "#141129", "#1f1a40"], ore = ["#ff8a4c", "#5ee2d6", "#ffc552", "#8f7cff"];
    return Array.from({ length: 40 * 24 }, (_, i) => {
      const x = i % 40, y = Math.floor(i / 40), o = r() < 0.05 && x > 28;
      return <rect key={i} x={x} y={y} width="1.02" height="1.02" fill={o ? ore[Math.floor(r() * ore.length)] : tone[Math.floor(r() * tone.length)]} opacity={o ? 0.75 : 1} />;
    });
  }, []);
  const L = LOOKS[scene.phase];
  return (
    <div className={clsx("wr-back", scene.cave && "cave")} aria-hidden="true">
      <div className="wr-world" style={{ "--sky-r1": L.ridges[0], "--sky-r2": L.ridges[1], "--sky-r3": L.ridges[2] } as CSSProperties}>
        {(Object.keys(LOOKS) as Phase[]).map((p) => (
          <div key={p} className="wr-sky" style={{ opacity: p === scene.phase ? 1 : 0, background: `linear-gradient(180deg, ${LOOKS[p].stops[0]}, ${LOOKS[p].stops[1]} 34%, ${LOOKS[p].stops[2]} 66%, ${LOOKS[p].stops[3]} 92%)` }} />
        ))}
        <div className="wr-stars" style={{ opacity: L.stars / 90 }}>{stars}</div>
        <svg className={clsx("wr-sun", L.moon && "moon")} viewBox="0 0 17 17" shapeRendering="crispEdges" style={{ left: `${scene.sun[0]}%`, bottom: `${scene.sun[1]}%`, fill: L.sun, filter: `drop-shadow(0 0 60px rgb(${L.glow} / .7))` }}>
          {DISC.map((c) => <rect key={`${c.x}-${c.y}`} x={c.x} y={c.y} width="1.02" height="1.02" />)}
        </svg>
        {RIDGES.map((d, i) => (
          <svg key={i} className={`sk-ridge r${i + 1}`} viewBox="0 0 2560 240" preserveAspectRatio="xMidYMax slice" shapeRendering="crispEdges"><path d={d} /></svg>
        ))}
      </div>
      <svg className="wr-rock" viewBox="0 0 40 24" preserveAspectRatio="xMidYMid slice" shapeRendering="crispEdges">{rock}</svg>
      <div className="wr-shade" />
    </div>
  );
}

function Heatmap({ w }: { w: Wrapped }) {
  const c = useMemo(() => calendar(w), [w]);
  const months = Array.from({ length: 12 }, (_, m) => new Date(w.year, m, 1).toLocaleDateString(locale(), { month: "short" }));
  return (
    <motion.div className="wr-heat" {...rise(3)}>
      <div className="wr-heat-grid" role="img" aria-label={tx("{0} gün oynadın", c.played)}>
        {c.weeks.map((wk, i) => (
          <span key={i}>
            {wk.map((d, j) => <i key={j} className={clsx(!d && "off", d?.date.getTime() === c.best?.date.getTime() && d && "best")} style={d && d.secs > 0 ? { background: `rgb(255 138 76 / ${0.3 + 0.7 * Math.sqrt(d.secs / c.max)})` } : undefined} title={d && d.secs > 0 ? `${d.date.toLocaleDateString(locale(), { day: "numeric", month: "long" })} · ${formatDuration(d.secs)}` : undefined} />)}
          </span>
        ))}
      </div>
      <div className="wr-heat-months">{months.map((m) => <span key={m}>{m}</span>)}</div>
    </motion.div>
  );
}

function Facts({ items }: { items: [string, string][] }) {
  return <dl className="wr-facts">{items.map(([k, v], i) => <motion.div key={k} {...rise(5 + i)}><dt>{k}</dt><dd>{v}</dd></motion.div>)}</dl>;
}

function Skyline({ hours, peak }: { hours: number[]; peak: number }) {
  const max = Math.max(...hours);
  return (
    <div className="wr-hours" role="img" aria-label={tx("En çok saat {0} civarında oynadın", `${String(peak).padStart(2, "0")}:00`)}>
      {hours.map((h, i) => (
        <span key={i} className={clsx(i === peak && "peak")}>
          <motion.i initial={{ scaleY: 0 }} animate={{ scaleY: 1 }} transition={{ delay: 0.35 + i * 0.025, duration: 0.7, ease: [0.22, 1, 0.36, 1] }} style={{ height: `${Math.max(3, (h / max) * 100)}%` }} />
          <em>{i % 6 === 0 || i === peak ? String(i).padStart(2, "0") : ""}</em>
        </span>
      ))}
    </div>
  );
}

function Share({ w, skin }: { w: Wrapped; skin: { dataUrl: string; slim: boolean } }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [busy, setBusy] = useState<null | "save" | "copy">(null);
  const [msg, setMsg] = useState("");
  const player = useAccounts((s) => s.active()?.username) ?? useSettings.getState().offlineName;
  useEffect(() => {
    if (ref.current) void drawCard(ref.current, w, player, skin);
  }, [w, player, skin]);
  const act = async (kind: "save" | "copy") => {
    if (!ref.current || busy) return;
    setBusy(kind);
    try {
      const png = await toBase64(ref.current);
      if (kind === "copy") {
        await api.copyPngBytes(png);
        setMsg(tx("Kart panoda; istediğin yere yapıştır."));
      } else {
        const dest = await saveDialog({ defaultPath: `west-${w.year}.png`, filters: [{ name: "PNG", extensions: ["png"] }] });
        if (dest) {
          await api.exportPng(dest, png);
          setMsg(tx("Kart kaydedildi."));
        }
      }
    } catch (e) {
      setMsg(errorText(e));
    } finally {
      setBusy(null);
    }
  };
  return (
    <div className="wr-share">
      <div>
        <Head kicker={tx("Yeni şafak")} note={tx("Kartta dünya ve sunucu adların yazmaz.")}>{tx("Yılını paylaş")}</Head>
        <motion.div className="wr-actions" {...rise(3)}>
          <button className="btn btn-primary btn-lg" disabled={!!busy} onClick={() => void act("save")}>{busy === "save" ? <Loader2 size={17} className="spin" /> : <Download size={17} />} {tx("Resmi kaydet")}</button>
          <button className="btn btn-ghost btn-lg" disabled={!!busy} onClick={() => void act("copy")}>{busy === "copy" ? <Loader2 size={17} className="spin" /> : <Copy size={17} />} {tx("Kopyala")}</button>
        </motion.div>
        <p className="wr-msg" role="status">{msg}</p>
      </div>
      <motion.canvas ref={ref} width={1080} height={1920} className="wr-card" role="img" aria-label={tx("{0} özet kartı", w.year)} initial={{ opacity: 0, y: 60, rotate: 5 }} animate={{ opacity: 1, y: 0, rotate: 2 }} transition={{ delay: 0.3, duration: 0.8, ease: [0.22, 1, 0.36, 1] }} />
    </div>
  );
}

function useScenes(w: Wrapped | null, skin: { dataUrl: string; slim: boolean }): Scene[] {
  const instances = useInstances((s) => s.instances);
  return useMemo(() => {
    if (!w) return [];
    const s = w.stats, out: Scene[] = [];
    const c = calendar(w), peak = peakHour(w), km = s.distanceCm / 1e5;
    const since = w.first ? tx("Sayılar dünyalarının başından beri toplam.") : undefined;
    out.push({
      id: "intro", phase: "dawn", sun: [18, 16],
      body: <Head kicker={tx("West Client yıl özeti")} note={tx("Bütün bir yıl, tek bir gün gibi. Güneş doğuyor.")}><span className="wr-year">{w.year}</span></Head>,
    });
    const nights = w.total / 86400;
    out.push({
      id: "total", phase: "day", sun: [86, 78],
      body: (
        <>
          <Head kicker={tx("Bu yıl Minecraft'ta")} note={nights >= 1 ? tx("Hiç uyumadan {0} gün demek.", num(nights, 1)) : tx("{0} kez oyuna girdin.", num(w.sessions))}>
            <Count to={hoursOf(w.total)} digits={w.total >= 36000 ? 0 : 1} /> <small>{tx("saat")}</small>
          </Head>
          <Heatmap w={w} />
          <Facts items={[
            [tx("Oynadığın gün"), num(c.played)],
            [tx("En uzun seri"), tx("{0} gün", c.streak)],
            ...(c.best ? [[tx("En yoğun gün"), `${c.best.date.toLocaleDateString(locale(), { day: "numeric", month: "long" })} · ${formatDuration(c.best.secs)}`] as [string, string]] : []),
            ...(w.longest > 0 ? [[tx("En uzun oturum"), formatDuration(w.longest)] as [string, string]] : []),
          ]} />
        </>
      ),
    });
    if (w.packs.length) {
      const top = w.packs[0];
      out.push({
        id: "packs", phase: "day", sun: [80, 66],
        body: (
          <>
            <Head kicker={tx("Yılın paketi")} note={w.packs.length > 1 ? tx("{0} paket oynadın; gönlün hep buraya döndü.", w.packs.length) : tx("Başkasına gönlün kaymadı.")}>{top.name}</Head>
            <Bars unit={formatDuration} items={w.packs.slice(0, 5).map((p) => {
              const inst = instances.find((i) => i.id === p.id);
              return { ...p, icon: inst ? <InstanceIcon instance={inst} size={34} /> : undefined };
            })} />
          </>
        ),
      });
    }
    if (peak !== null) {
      out.push({
        id: "hours", phase: "dusk", sun: [90, 44],
        body: (
          <>
            <Head kicker={tx("Senin saatin")} note={hourMood(peak)}>{`${String(peak).padStart(2, "0")}:00`}</Head>
            <Skyline hours={w.hours} peak={peak} />
          </>
        ),
      });
    }
    if (km >= 0.5) {
      const as = distanceAs(km);
      out.push({
        id: "distance", phase: "dusk", sun: [88, 22],
        body: (
          <>
            <Head kicker={tx("Rotan")} note={as}><Count to={km} digits={km < 20 ? 1 : 0} /> <small>{tx("kilometre")}</small></Head>
            <motion.svg className="wr-route" viewBox="0 0 600 90" aria-hidden="true" shapeRendering="crispEdges" {...rise(3)}>
              {Array.from({ length: 30 }, (_, i) => {
                const y = Math.round((45 + Math.sin(i * 0.55) * 26) / 6) * 6;
                return <motion.rect key={i} x={i * 20} y={y} width="11" height="11" fill={i === 29 ? "#ff8a4c" : "#fff"} initial={{ opacity: 0 }} animate={{ opacity: i === 29 ? 1 : 0.35 + i / 60 }} transition={{ delay: 0.6 + i * 0.05, duration: 0.15 }} />;
              })}
            </motion.svg>
            <Facts items={[...(s.jumps ? [[tx("Zıplama"), num(s.jumps)] as [string, string]] : []), ...(since ? [[tx("Not"), since] as [string, string]] : [])]} />
          </>
        ),
      });
    }
    if (s.mined > 0) {
      out.push({
        id: "mined", phase: "dusk", sun: [90, 8], cave: true,
        body: (
          <>
            <Head kicker={tx("Yerin altında")} note={s.diamonds > 0 ? tx("Aralarında {0} elmas cevheri vardı.", num(s.diamonds)) : tx("Elmas yok. Belki seneye.")}><Count to={s.mined} /> <small>{tx("blok kazdın")}</small></Head>
            {s.blocks.length > 0 && <Bars unit={(n) => num(n)} items={s.blocks.slice(0, 5)} />}
          </>
        ),
      });
    }
    if (s.kills > 0 || s.deaths > 0) {
      out.push({
        id: "fight", phase: "night", sun: [88, 42],
        body: (
          <>
            <Head kicker={tx("Gece çöktü")} note={s.nemesis ? tx("Baş düşmanın: {0}. Seni {1} kez öldürdü.", s.nemesis.name, num(s.nemesis.count)) : s.deaths === 0 ? tx("Ve bir kez bile ölmedin.") : undefined}>
              <Count to={s.kills} /> <small>{tx("yaratık öldürdün")}</small>
            </Head>
            {s.mobs.length > 0 && <Bars unit={(n) => num(n)} items={s.mobs.slice(0, 4)} />}
            <Facts items={[[tx("Ölüm"), num(s.deaths)]]} />
          </>
        ),
      });
    }
    if (w.places.length) {
      out.push({
        id: "places", phase: "night", sun: [82, 64],
        body: (
          <>
            <Head kicker={tx("Eve dönüş")} note={w.places[0].server ? tx("Yılın çoğu bu sunucuda geçti.") : tx("Yılın çoğu bu dünyada geçti.")}>{w.places[0].name}</Head>
            <Bars unit={formatDuration} items={w.places.slice(0, 5).map((p) => ({ id: `${p.server}:${p.name}`, name: p.name, count: p.secs }))} />
          </>
        ),
      });
    }
    const who = PERSONA[persona(w)];
    out.push({
      id: "persona", phase: "night", sun: [74, 58],
      body: (
        <div className="wr-persona">
          <Head kicker={tx("Bu yılki sen")} note={who.line}>{who.name}</Head>
          <motion.div className="wr-skin" {...rise(2)} onPointerDown={(e) => e.stopPropagation()}>
            <Suspense fallback={null}><SkinPreview3D dataUrl={skin.dataUrl} slim={skin.slim} animation="pose" autoRotate={false} width={340} height={440} /></Suspense>
          </motion.div>
        </div>
      ),
    });
    out.push({ id: "share", phase: "dawn", sun: [24, 14], body: <Share w={w} skin={skin} /> });
    return out;
  }, [w, skin, instances]);
}

export default function WrappedStory() {
  const hide = useWrapped((s) => s.hide);
  const markSeen = useWrapped((s) => s.markSeen);
  const still = useSettings((s) => s.settings.theme.reduceMotion);
  const own = useAccounts((s) => s.skins.find((k) => k.id === s.active()?.skinId));
  const ashi = useAshi((s) => s.skin);
  const skin = useMemo(() => (own ? { dataUrl: own.dataUrl, slim: own.slim } : ashi), [own, ashi]);
  const [year, setYear] = useState<number | null>(null);
  const [data, setData] = useState<Wrapped | null>(null);
  const [error, setError] = useState("");
  const [at, setAt] = useState(0);
  const [paused, setPaused] = useState(still);
  const [held, setHeld] = useState(false);
  const root = useRef<HTMLDivElement>(null);
  const fill = useRef<HTMLElement>(null);
  const press = useRef(0);

  useEffect(() => {
    let live = true;
    setError("");
    api.wrapped(year, getLang()).then((d) => {
      if (!live) return;
      setData(d);
      setAt(0);
      if (d.total >= MIN_TOTAL) markSeen(d.year);
    }).catch((e) => live && setError(errorText(e)));
    return () => { live = false; };
  }, [year, markSeen]);

  const enough = !!data && data.total >= MIN_TOTAL;
  const scenes = useScenes(enough ? data : null, skin);
  const last = scenes.length - 1;
  const scene = scenes[Math.min(at, last)];
  const go = (d: number) => setAt((v) => Math.max(0, Math.min(last, v + d)));
  const running = enough && !paused && !held && at < last;

  // Süre çubuğu doğrudan stile yazar: saniyede 60 kez bütün hikâye yeniden çizilmesin
  const spent = useRef(0);
  useEffect(() => { spent.current = 0; }, [at]);
  useEffect(() => {
    if (fill.current) fill.current.style.transform = `scaleX(${spent.current})`;
    if (!running) return;
    let raf = 0, prev = performance.now();
    const step = (now: number) => {
      spent.current += Math.min(100, now - prev) / 1000 / SECONDS;
      prev = now;
      if (fill.current) fill.current.style.transform = `scaleX(${Math.min(1, spent.current)})`;
      if (spent.current >= 1) return setAt((v) => v + 1);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [running, at]);

  useEffect(() => {
    const before = document.activeElement as HTMLElement | null;
    root.current?.focus({ preventScroll: true });
    return () => before?.isConnected ? before.focus({ preventScroll: true }) : undefined;
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const onButton = (e.target as HTMLElement)?.closest?.("button, select");
      if (e.key === "Escape") hide();
      else if (e.key === "ArrowRight") go(1);
      else if (e.key === "ArrowLeft") go(-1);
      else if (e.key === " " && !onButton) setPaused((p) => !p);
      else if (e.key === "Tab") {
        const items = Array.from(root.current?.querySelectorAll<HTMLElement>("button:not([disabled]), select") ?? []).filter((x) => x.offsetParent);
        const i = items.indexOf(document.activeElement as HTMLElement);
        if (items.length) items[(i + (e.shiftKey ? -1 : 1) + items.length) % items.length].focus();
      } else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }); // go her çizimde yenilenir

  const quiet: Scene = { id: "wait", phase: "dawn", sun: [18, 8], body: null };
  return (
    <motion.div ref={root} className="wr" role="dialog" aria-modal="true" aria-label={tx("Yılın özeti")} tabIndex={-1} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.35 }}>
      <Backdrop scene={scene ?? quiet} />
      <div className="wr-top" data-tauri-drag-region>
        <div className="wr-progress" aria-hidden="true">
          {scenes.map((s, i) => <span key={s.id}>{i < at ? <i style={{ transform: "none" }} /> : i === at ? <i ref={fill} style={at === last ? { transform: "none" } : undefined} /> : null}</span>)}
        </div>
        {data && data.years.length > 1 && (
          <select className="wr-years" value={data.year} onChange={(e) => setYear(Number(e.target.value))} aria-label={tx("Yıl")}>
            {data.years.map((y) => <option key={y} value={y}>{y}</option>)}
          </select>
        )}
        {enough && <button className="icon-btn" onClick={() => setPaused((p) => !p)} aria-label={paused ? tx("Sürdür") : tx("Duraklat")}>{paused ? <Play size={17} /> : <Pause size={17} />}</button>}
        <button className="icon-btn" onClick={hide} aria-label={tx("Kapat")}><X size={18} /></button>
      </div>
      {scene ? (
        <div
          key={`${data!.year}-${scene.id}`}
          className={clsx("wr-scene", `s-${scene.id}`)}
          aria-live="polite"
          onPointerDown={() => { press.current = performance.now(); setHeld(true); }}
          onPointerLeave={() => setHeld(false)}
          onPointerUp={(e) => {
            setHeld(false);
            // Basılı tutmak duraklatır; kısa tıklama ileri/geri götürür
            if (performance.now() - press.current > 260 || (e.target as HTMLElement).closest("button")) return;
            const box = e.currentTarget.getBoundingClientRect();
            go(e.clientX - box.left < box.width * 0.3 ? -1 : 1);
          }}
        >
          <div className="wr-in">{scene.body}</div>
        </div>
      ) : (
        <div className="wr-scene"><div className="wr-in">
          {error ? <Head kicker={tx("Yılın özeti")} note={error}>{tx("Özet hazırlanamadı")}</Head>
            : data ? <Head kicker={String(data.year)} note={tx("Biraz daha oyna; yılın özeti burada birikir.")}>{tx("Gün daha yeni ağarıyor")}</Head>
            : <p className="wr-kicker"><Loader2 size={16} className="spin" /> {tx("Yılın toparlanıyor…")}</p>}
        </div></div>
      )}
      {enough && (
        <div className="wr-nav">
          <button className="icon-btn" disabled={at === 0} onClick={() => go(-1)} aria-label={tx("Önceki")}><ChevronLeft size={20} /></button>
          <button className="icon-btn" disabled={at === last} onClick={() => go(1)} aria-label={tx("Sonraki")}><ChevronRight size={20} /></button>
        </div>
      )}
    </motion.div>
  );
}
