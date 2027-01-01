import { createContext, useContext, useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { convertFileSrc } from "@tauri-apps/api/core";
import { MotionConfig, motion } from "framer-motion";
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
import { Pack } from "./pack";
import { World } from "./world";

/**
 * Yılın özeti: bütün yıl tek bir gün gibi anlatılır. Oyuncunun karakteri 3B bir patikada bölümden bölüme koşar,
 * güneş yol boyunca ilerler, zindana inilir, gece olur ve yeni şafakta paylaşım kartı çıkar. Verisi olmayan
 * bölüm hiç gösterilmez. 3B açılamazsa aynı hikâye düz gökyüzü ve çizimlerle sürer.
 */

const SECONDS = 10;
/** Yazılar, karakter yoldayken beklesin (sn) */
const Wait = createContext(0.25);
/** Animasyonlar kapalı: her bölüm bitmiş hâliyle durur */
const Still = createContext(false);

type SkinRef = { dataUrl: string; slim: boolean };

interface Scene {
  id: string;
  phase: Phase;
  /** Güneş ya da ayın yeri (yüzde) */
  sun: [number, number];
  cave?: boolean;
  secs?: number;
  body: ReactNode;
}

const EASE = [0.22, 1, 0.36, 1] as const;

/** Sayaç: her hane kendi makarasında döner ve sırayla durur */
function Count({ to, digits = 0 }: { to: number; digits?: number }) {
  const still = useContext(Still);
  const wait = useContext(Wait);
  const text = num(digits ? to : Math.round(to), digits);
  if (still) return <>{text}</>;
  let k = 0;
  return (
    <span className="wr-count" role="text" aria-label={text}>
      {[...text].map((ch, i) => {
        if (!/\d/.test(ch)) return <span key={i} aria-hidden="true">{ch}</span>;
        const n = k++;
        return (
          <span key={i} className="wr-reel" aria-hidden="true">
            <b>{ch}</b>
            <motion.i initial={{ y: "0%" }} animate={{ y: `${-((10 + Number(ch)) / 20) * 100}%` }} transition={{ delay: wait + 0.1, duration: 1.3 + n * 0.22, ease: [0.16, 1, 0.3, 1] }}>
              {Array.from({ length: 20 }, (_, d) => <u key={d}>{d % 10}</u>)}
            </motion.i>
          </span>
        );
      })}
    </span>
  );
}

/** Başlık harf harf yerine oturur; kelimeler bölünmez */
function Letters({ text }: { text: string }) {
  const still = useContext(Still);
  const wait = useContext(Wait);
  if (still) return <>{text}</>;
  let k = 0;
  const step = Math.min(0.035, 0.7 / text.length);
  return (
    <span role="text" aria-label={text}>
      {text.split(" ").map((w, i) => (
        <span key={i} aria-hidden="true">{i > 0 && " "}<span className="wr-word">
          {[...w].map((ch, j) => <motion.span key={j} initial={{ y: "70%", rotate: 14, opacity: 0 }} animate={{ y: 0, rotate: 0, opacity: 1 }} transition={{ delay: wait + 0.08 + k++ * step, type: "spring", stiffness: 420, damping: 24 }}>{ch}</motion.span>)}
        </span></span>
      ))}
    </span>
  );
}

function Rise({ i, children, className, as = "div" }: { i: number; children: ReactNode; className?: string; as?: "div" | "p" | "li" }) {
  const wait = useContext(Wait);
  const M = motion[as];
  return <M className={className} initial={{ opacity: 0, x: -34 }} animate={{ opacity: 1, x: 0 }} transition={{ delay: wait + i * 0.09, duration: 0.6, ease: EASE }}>{children}</M>;
}

function Head({ kicker, children, note }: { kicker: string; children: ReactNode; note?: ReactNode }) {
  const wait = useContext(Wait);
  return (
    <header className="wr-head">
      <Rise as="p" i={0} className="wr-kicker">{kicker}</Rise>
      <motion.h2 className="wr-title" initial={{ opacity: 0 }} animate={{ opacity: 1 }} transition={{ delay: wait, duration: 0.25 }}>{typeof children === "string" ? <Letters text={children} /> : children}</motion.h2>
      {note && <Rise as="p" i={5} className="wr-note">{note}</Rise>}
    </header>
  );
}

function Bars({ items, unit }: { items: { id: string; name: string; count: number; icon?: ReactNode }[]; unit: (n: number) => string }) {
  const max = Math.max(...items.map((i) => i.count));
  const wait = useContext(Wait);
  return (
    <ol className="wr-bars">
      {items.map((it, i) => (
        <Rise as="li" key={it.id} i={6 + i * 1.4}>
          <span className="wr-bar-ico">{it.icon ?? i + 1}</span>
          <span className="wr-bar-text"><b className="truncate">{it.name}</b><em>{unit(it.count)}</em></span>
          <i className="wr-bar"><motion.i initial={{ scaleX: 0 }} animate={{ scaleX: it.count / max }} transition={{ delay: wait + 0.75 + i * 0.13, duration: 1, ease: EASE }} /></i>
        </Rise>
      ))}
    </ol>
  );
}

/** 3B dünya: hikâye boyunca tek kez kurulur, sahne değişince yalnızca hedefi değişir */
function Stage({ data, player, skin, scenes, at, onFail }: { data: Wrapped; player: string; skin: SkinRef; scenes: Scene[]; at: number; onFail: () => void }) {
  const host = useRef<HTMLDivElement>(null);
  const world = useRef<World | null>(null);
  const still = useContext(Still);
  const light = useSettings((s) => s.settings.accessibility.performanceMode);
  const now = useRef(at);
  now.current = at;
  const list = useRef(scenes);
  list.current = scenes;
  useEffect(() => {
    if (!host.current) return;
    const icons = data.packs.slice(0, 3).map((p) => {
      const icon = useInstances.getState().instances.find((i) => i.id === p.id)?.icon;
      return icon ? convertFileSrc(icon) : null;
    });
    let w: World | null = null, live = true;
    // Etiketler tuvale yazılır: yazı tipi hazır olmalı
    const mobs = [...data.stats.mobs.map((m) => m.id.replace(/^.*:/, "")), "zombie", "cow", "sheep", "pig", "chicken"];
    const fonts = document.fonts.load('700 44px "Plus Jakarta Sans Variable"').catch(() => []);
    void Promise.all([Pack.load(mobs), fonts]).then(([pack]) => {
      if (!live || !host.current) return;
      try {
        w = new World(host.current, { data, player, skin, icons, still, light, pack, scenes: list.current }, onFail);
        world.current = w;
        const s = list.current[now.current];
        if (s) w.show(now.current, s.sun);
        host.current.classList.add("on");
        // Arkadaş ve rakiplerin kendi skinleri ağdan gelir; gelene kadar varsayılan skin durur
        const names = [...data.mates.map((m) => m.name), ...data.duel.rivals.map((x) => x.name)];
        if (names.length) void api.wrappedFaces([...new Set(names)]).then((f) => f.forEach((x) => live && w?.face(x.name, x.dataUrl, x.slim))).catch(() => {});
      } catch (e) {
        console.warn("3B özet açılamadı", e);
        onFail();
      }
    });
    return () => { live = false; world.current = null; w?.dispose(); };
  }, [data, player, skin, still, light, onFail]);
  useEffect(() => {
    const s = list.current[at];
    if (s) world.current?.show(at, s.sun);
  }, [at]);
  return <div ref={host} className="wr-stage" aria-hidden="true" />;
}

function Backdrop({ scene, solid, children }: { scene: Scene; solid: boolean; children?: ReactNode }) {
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
    <div className={clsx("wr-back", scene.cave && "cave", solid && "solid")} aria-hidden="true">
      <div className="wr-world" style={{ "--sky-r1": L.ridges[0], "--sky-r2": L.ridges[1], "--sky-r3": L.ridges[2] } as CSSProperties}>
        {(Object.keys(LOOKS) as Phase[]).map((p) => (
          <div key={p} className="wr-sky" style={{ opacity: p === scene.phase ? 1 : 0, background: `linear-gradient(180deg, ${LOOKS[p].stops[0]}, ${LOOKS[p].stops[1]} ${solid ? 20 : 34}%, ${LOOKS[p].stops[2]} ${solid ? 40 : 66}%, ${LOOKS[p].stops[3]} ${solid ? 56 : 92}%)` }} />
        ))}
        <div className="wr-stars" style={{ opacity: L.stars / 90 }}>{stars}</div>
        <svg className={clsx("wr-sun", L.moon && "moon")} viewBox="0 0 17 17" shapeRendering="crispEdges" style={{ left: `${scene.sun[0]}%`, bottom: `${solid ? 46 + scene.sun[1] * 0.5 : scene.sun[1]}%`, fill: L.sun, filter: `drop-shadow(0 0 60px rgb(${L.glow} / .7))` }}>
          {DISC.map((c) => <rect key={`${c.x}-${c.y}`} x={c.x} y={c.y} width="1.02" height="1.02" />)}
        </svg>
        {RIDGES.map((d, i) => (
          <svg key={i} className={`sk-ridge r${i + 1}`} viewBox="0 0 2560 240" preserveAspectRatio="xMidYMax slice" shapeRendering="crispEdges"><path d={d} /></svg>
        ))}
      </div>
      <svg className="wr-rock" viewBox="0 0 40 24" preserveAspectRatio="xMidYMid slice" shapeRendering="crispEdges">{rock}</svg>
      {children}
      <div className="wr-shade" />
    </div>
  );
}

function Heatmap({ w }: { w: Wrapped }) {
  const c = useMemo(() => calendar(w), [w]);
  const months = Array.from({ length: 12 }, (_, m) => new Date(w.year, m, 1).toLocaleDateString(locale(), { month: "short" }));
  return (
    <Rise i={3} className="wr-heat">
      <div className="wr-heat-grid" role="img" aria-label={tx("{0} gün oynadın", c.played)}>
        {c.weeks.map((wk, i) => (
          <span key={i}>
            {wk.map((d, j) => <i key={j} className={clsx(!d && "off", d?.date.getTime() === c.best?.date.getTime() && d && "best")} style={d && d.secs > 0 ? { background: `rgb(255 138 76 / ${0.3 + 0.7 * Math.sqrt(d.secs / c.max)})` } : undefined} title={d && d.secs > 0 ? `${d.date.toLocaleDateString(locale(), { day: "numeric", month: "long" })} · ${formatDuration(d.secs)}` : undefined} />)}
          </span>
        ))}
      </div>
      <div className="wr-heat-months">{months.map((m) => <span key={m}>{m}</span>)}</div>
    </Rise>
  );
}

function Facts({ items }: { items: [string, string][] }) {
  return <dl className="wr-facts">{items.map(([k, v], i) => <Rise key={k} i={8 + i * 1.5}><dt>{k}</dt><dd>{v}</dd></Rise>)}</dl>;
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

function Share({ w, skin, player }: { w: Wrapped; skin: SkinRef; player: string }) {
  const ref = useRef<HTMLCanvasElement>(null);
  const [busy, setBusy] = useState<null | "save" | "copy">(null);
  const [msg, setMsg] = useState("");
  const wait = useContext(Wait);
  const tilt = useRef<HTMLDivElement>(null);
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
        <Rise i={7} className="wr-actions">
          <button className="btn btn-primary btn-lg" disabled={!!busy} onClick={() => void act("save")}>{busy === "save" ? <Loader2 size={17} className="spin" /> : <Download size={17} />} {tx("Resmi kaydet")}</button>
          <button className="btn btn-ghost btn-lg" disabled={!!busy} onClick={() => void act("copy")}>{busy === "copy" ? <Loader2 size={17} className="spin" /> : <Copy size={17} />} {tx("Kopyala")}</button>
        </Rise>
        <p className="wr-msg" role="status">{msg}</p>
      </div>
      <motion.div className="wr-card-in" initial={{ opacity: 0, y: 160, rotateY: -200, scale: 0.7 }} animate={{ opacity: 1, y: 0, rotateY: 0, scale: 1 }} transition={{ delay: wait + 0.2, duration: 1.5, ease: EASE }}>
        <div
          ref={tilt}
          className="wr-tilt"
          onPointerMove={(e) => {
            const b = e.currentTarget.getBoundingClientRect(), x = (e.clientX - b.left) / b.width - 0.5, y = (e.clientY - b.top) / b.height - 0.5;
            tilt.current?.style.setProperty("transform", `rotateY(${x * 22}deg) rotateX(${-y * 16}deg)`);
          }}
          onPointerLeave={() => tilt.current?.style.removeProperty("transform")}
        >
          <canvas ref={ref} width={1080} height={1920} className="wr-card" role="img" aria-label={tx("{0} özet kartı", w.year)} />
        </div>
      </motion.div>
    </div>
  );
}

function useScenes(w: Wrapped | null, skin: SkinRef, player: string, solid: boolean): Scene[] {
  const instances = useInstances((s) => s.instances);
  return useMemo(() => {
    if (!w) return [];
    const s = w.stats, out: Scene[] = [];
    const c = calendar(w), peak = peakHour(w), km = s.distanceCm / 1e5;
    const since = w.first ? tx("Sayılar dünyalarının başından beri toplam.") : undefined;
    out.push({
      id: "intro", phase: "dawn", sun: [18, 16],
      secs: 8,
      body: (
        <Head kicker={tx("West Client yıl özeti")} note={tx("Bütün bir yıl, tek bir gün gibi. Güneş doğuyor.")}>
          {solid ? (player ? tx("{0}, yılın hazır", player) : tx("Yılın hazır")) : <span className="wr-year">{w.year}</span>}
        </Head>
      ),
    });
    const nights = w.total / 86400;
    out.push({
      id: "total", phase: "day", sun: [86, 78],
      body: (
        <>
          <Head kicker={tx("Bu yıl Minecraft'ta")} note={nights >= 1 ? tx("Hiç uyumadan {0} gün demek.", num(nights, 1)) : tx("{0} kez oyuna girdin.", num(w.sessions))}>
            <Count to={hoursOf(w.total)} digits={w.total >= 36000 ? 0 : 1} /> <small>{tx("saat")}</small>
          </Head>
          {!solid && <Heatmap w={w} />}
          <Facts items={[
            [tx("Oynadığın gün"), num(c.played)],
            [tx("En uzun seri"), tx("{0} gün", c.streak)],
            ...(c.best ? [[tx("En yoğun gün"), `${c.best.date.toLocaleDateString(locale(), { day: "numeric", month: "long" })} · ${formatDuration(c.best.secs)}`] as [string, string]] : []),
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
            {!solid && <Skyline hours={w.hours} peak={peak} />}
            <Facts items={[[tx("Oturum"), num(w.sessions)], ...(w.longest > 0 ? [[tx("En uzun oturum"), formatDuration(w.longest)] as [string, string]] : [])]} />
          </>
        ),
      });
    }
    if (km >= 0.5) {
      const as = distanceAs(km);
      out.push({
        id: "distance", phase: "dusk", sun: [88, 22], secs: 11,
        body: (
          <>
            <Head kicker={tx("Rotan")} note={as}><Count to={km} digits={km < 20 ? 1 : 0} /> <small>{tx("kilometre")}</small></Head>
            <Facts items={[...(s.jumps ? [[tx("Zıplama"), num(s.jumps)] as [string, string]] : []), ...(since ? [[tx("Not"), since] as [string, string]] : [])]} />
          </>
        ),
      });
    }
    if (s.kills > 0 || s.deaths > 0) {
      out.push({
        id: "fight", phase: "dusk", sun: [90, 8], cave: true, secs: 11.5,
        body: (
          <>
            <Head kicker={tx("Yerin altında")} note={s.nemesis ? tx("Baş düşmanın: {0}. Seni {1} kez öldürdü.", s.nemesis.name, num(s.nemesis.count)) : s.deaths === 0 ? tx("Ve bir kez bile ölmedin.") : undefined}>
              <Count to={s.kills} /> <small>{tx("yaratık öldürdün")}</small>
            </Head>
            {s.mobs.length > 0 && <Bars unit={(n) => num(n)} items={s.mobs.slice(0, 4)} />}
            <Facts items={[[tx("Ölüm"), num(s.deaths)]]} />
          </>
        ),
      });
    }
    const d = w.duel;
    if (d.kills > 0 || d.deaths > 0) {
      out.push({
        id: "duel", phase: "dusk", sun: [88, 10], secs: 11.5,
        body: (
          <>
            <Head kicker={tx("Arenada")} note={d.slayer ? tx("En zorlu rakibin: {0}. Seni {1} kez yendi.", d.slayer.name, num(d.slayer.count)) : d.rivals.length ? undefined : tx("Rakiplerinin adları oyun kayıtlarında kalmamış.")}>
              <Count to={d.kills} /> <small>{tx("oyuncu yendin")}</small>
            </Head>
            {d.rivals.length > 0 && <Bars unit={(n) => num(n)} items={d.rivals.map((x) => ({ id: x.name, name: x.name, count: x.count }))} />}
            {d.deaths > 0 && <Facts items={[[tx("Yenilgi"), num(d.deaths)]]} />}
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
    if (w.mates.length) {
      out.push({
        id: "mates", phase: "night", sun: [78, 70],
        body: (
          <>
            <Head kicker={tx("Ateşin başında")} note={w.mates.length > 1 ? tx("Bu yıl {0} kişiyle aynı dünyayı paylaştın.", w.mates.length) : tx("Bu yıl aynı dünyayı paylaştınız.")}>{w.mates[0].name}</Head>
            <Bars unit={formatDuration} items={w.mates.slice(0, 5).map((m) => ({ id: m.name, name: m.name, count: m.secs }))} />
          </>
        ),
      });
    }
    const who = PERSONA[persona(w)];
    out.push({
      id: "persona", phase: "night", sun: [74, 58],
      body: (
        <Head kicker={player ? tx("Bu yılki {0}", player) : tx("Bu yılki sen")} note={who.line}>{who.name}</Head>
      ),
    });
    out.push({ id: "share", phase: "dawn", sun: [24, 14], body: <Share w={w} skin={skin} player={player} /> });
    return out;
  }, [w, skin, instances, player, solid]);
}

export default function WrappedStory() {
  const hide = useWrapped((s) => s.hide);
  const markSeen = useWrapped((s) => s.markSeen);
  // Performans modu animasyonları hız için kısar; özet yine oynar, yalnızca daha hafif çizilir.
  // Animasyonları ayrıca kapatan biri burada tek dokunuşla açabilir.
  const reduced = useSettings((s) => s.settings.theme.reduceMotion && !s.settings.accessibility.performanceMode);
  const [play, setPlay] = useState(false);
  const still = reduced && !play;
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

  // Gerçek oyuncu adı: açık hesap, yoksa oyunun kendi kaydı, yoksa çevrimdışı ad. "Player" gibi yer tutucular yazılmaz.
  const account = useAccounts((s) => s.active()?.username ?? s.accounts[0]?.username);
  const offline = useSettings((s) => s.offlineName);
  const player = [account, data?.player, offline].find((n) => n && !/^(player|oyuncu|spieler)$/i.test(n)) ?? "";
  const [solid, setSolid] = useState(true);
  const fail = useRef(() => setSolid(false)).current;

  const enough = !!data && data.total >= MIN_TOTAL;
  const scenes = useScenes(enough ? data : null, skin, player, solid);
  const last = scenes.length - 1;
  const scene = scenes[Math.min(at, last)];
  // Karakter yoldayken yazı bekler: zindana iniş ve çıkış daha uzun sürer
  const came = useRef<Scene | undefined>(undefined);
  const wait = useRef(0.4);
  if (scene && came.current?.id !== scene.id) {
    wait.current = still || !solid ? 0.25 : !came.current ? 0.7 : scene.cave ? 2 : came.current.cave ? 1.5 : 0.75;
    came.current = scene;
  }
  // Eski bölümün yazısı kısa süre kalıp kayarak çıkar
  const [shown, setShown] = useState<Scene | undefined>(undefined);
  const [leaving, setLeaving] = useState<Scene | null>(null);
  if (scene !== shown) {
    setShown(scene);
    if (shown?.id !== scene?.id) setLeaving(still || !scene || !shown ? null : shown);
  }
  useEffect(() => {
    if (!leaving) return;
    const id = window.setTimeout(() => setLeaving(null), 300);
    return () => window.clearTimeout(id);
  }, [leaving]);
  const secs = (scene?.secs ?? SECONDS) + (solid ? wait.current : 0);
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
      spent.current += Math.min(100, now - prev) / 1000 / secs;
      prev = now;
      if (fill.current) fill.current.style.transform = `scaleX(${Math.min(1, spent.current)})`;
      if (spent.current >= 1) return setAt((v) => v + 1);
      raf = requestAnimationFrame(step);
    };
    raf = requestAnimationFrame(step);
    return () => cancelAnimationFrame(raf);
  }, [running, at, secs]);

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
    <MotionConfig reducedMotion={still ? "always" : "never"}>
    <Still.Provider value={still}>
    <motion.div ref={root} className={clsx("wr", !still && "live")} role="dialog" aria-modal="true" aria-label={tx("Yılın özeti")} tabIndex={-1} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.35 }}>
      <Backdrop scene={scene ?? quiet} solid={enough && solid}>{enough && solid && <Stage key={data.year} data={data} player={player} skin={skin} scenes={scenes} at={Math.min(at, last)} onFail={fail} />}</Backdrop>
      <div className="wr-top" data-tauri-drag-region>
        <div className="wr-progress" aria-hidden="true">
          {scenes.map((s, i) => <span key={s.id}>{i < at ? <i style={{ transform: "none" }} /> : i === at ? <i ref={fill} style={at === last ? { transform: "none" } : undefined} /> : null}</span>)}
        </div>
        {data && data.years.length > 1 && (
          <select className="wr-years" value={data.year} onChange={(e) => setYear(Number(e.target.value))} aria-label={tx("Yıl")}>
            {data.years.map((y) => <option key={y} value={y}>{y}</option>)}
          </select>
        )}
        {enough && still && <button className="btn btn-primary btn-sm" onClick={() => { setPlay(true); setPaused(false); }}><Play size={14} /> {tx("Animasyonları oynat")}</button>}
        {enough && !still && <button className="icon-btn" onClick={() => setPaused((p) => !p)} aria-label={paused ? tx("Sürdür") : tx("Duraklat")}>{paused ? <Play size={17} /> : <Pause size={17} />}</button>}
        <button className="icon-btn" onClick={hide} aria-label={tx("Kapat")}><X size={18} /></button>
      </div>
      <Wait.Provider value={wait.current}>
      {scene ? [leaving, scene].map((s) => s && (s === scene || s.id !== scene.id) && (
        <div
          key={`${data!.year}-${s.id}`}
          className={clsx("wr-scene", `s-${s.id}`, solid && "solid", s !== scene && "leaving")}
          aria-hidden={s !== scene}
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
          <div className="wr-in">{s.body}</div>
        </div>
      )) : (
        <div key="wait" className="wr-scene"><div className="wr-in">
          {error ? <Head kicker={tx("Yılın özeti")} note={error}>{tx("Özet hazırlanamadı")}</Head>
            : data ? <Head kicker={String(data.year)} note={tx("Biraz daha oyna; yılın özeti burada birikir.")}>{tx("Gün daha yeni ağarıyor")}</Head>
            : <p className="wr-kicker"><Loader2 size={16} className="spin" /> {tx("Yılın toparlanıyor…")}</p>}
        </div></div>
      )}
      </Wait.Provider>
      {enough && (
        <div className="wr-nav">
          <button className="icon-btn" disabled={at === 0} onClick={() => go(-1)} aria-label={tx("Önceki")}><ChevronLeft size={20} /></button>
          <button className="icon-btn" disabled={at === last} onClick={() => go(1)} aria-label={tx("Sonraki")}><ChevronRight size={20} /></button>
        </div>
      )}
    </motion.div>
    </Still.Provider>
    </MotionConfig>
  );
}
