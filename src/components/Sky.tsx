import { memo, useEffect, useMemo, useState } from "react";
import { phaseAt, useSkyMode, type SkyMode } from "@/lib/sky";

export type Phase = Exclude<SkyMode, "auto">;

export interface Look {
  /** Yukarıdan ufka gökyüzü durakları */
  stops: [string, string, string, string];
  sun: string;
  /** Güneş/ay yüksekliği: ufuk çizgisinden yukarı, pencere yüksekliğinin yüzdesi */
  lift: number;
  /** Güneş solda mı sağda mı (yüzde) */
  x: number;
  ridges: [string, string, string];
  stars: number;
  glow: string;
  moon?: boolean;
}

export const LOOKS: Record<Phase, Look> = {
  dusk: { stops: ["#0e0d33", "#47236e", "#d6506f", "#ff9a52"], sun: "#ffe0a3", lift: 24, x: 66, ridges: ["#3a1d5e", "#26134a", "#150d30"], stars: 26, glow: "255 140 80" },
  night: { stops: ["#04051a", "#0b0f3e", "#171d5c", "#28307f"], sun: "#e9edff", lift: 52, x: 22, ridges: ["#161b50", "#0f1440", "#090c2a"], stars: 90, glow: "120 130 255", moon: true },
  dawn: { stops: ["#13143c", "#51347f", "#e9778c", "#ffc27a"], sun: "#fff0c2", lift: 12, x: 30, ridges: ["#4b2f78", "#33205c", "#1b1238"], stars: 14, glow: "255 170 110" },
  day: { stops: ["#10357a", "#2a6bb8", "#66b0e6", "#bde2f4"], sun: "#fff6cf", lift: 58, x: 74, ridges: ["#2f679a", "#23517f", "#193c61"], stars: 0, glow: "255 240 190" },
};

export const rand = (s: number) => () => ((s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296);

/** Basamaklı (voxel) dağ silüeti: sabit tohumdan, her yenilemede aynı */
function ridgePath(seed: number, cols: number, base: number, amp: number, step: number): string {
  const r = rand(seed);
  let y = 0;
  const hs: number[] = [];
  for (let i = 0; i < cols; i++) {
    y += (r() - 0.5) * 2.2;
    y *= 0.94;
    hs.push(Math.round(y * 2) / 2);
  }
  const max = Math.max(...hs.map(Math.abs)) || 1;
  const H = 240;
  let d = `M0 ${H}`;
  hs.forEach((v) => {
    const top = Math.round(base - (v / max) * amp);
    d += ` V${top} h${step}`;
  });
  return `${d} V${H}Z`;
}

export const RIDGES = [
  ridgePath(11, 80, 100, 50, 32),
  ridgePath(29, 80, 150, 40, 32),
  ridgePath(53, 80, 198, 28, 32),
];

/** Piksel disk (güneş ya da ay) */
function disc(r: number): { x: number; y: number }[] {
  const out: { x: number; y: number }[] = [];
  for (let y = -r; y <= r; y++) for (let x = -r; x <= r; x++) if (x * x + y * y <= r * r + r * 0.4) out.push({ x: x + r, y: y + r });
  return out;
}
export const DISC = disc(8);

function Star({ i, seed }: { i: number; seed: number }) {
  const r = rand(seed * 977 + i * 131);
  const x = r() * 100, y = r() * 62, s = r() < 0.12 ? 3 : 2;
  const tw = r() < 0.3;
  return <i className={tw ? "sk-star tw" : "sk-star"} style={{ left: `${x}%`, top: `${y}%`, width: s, height: s, animationDelay: `${(r() * 6).toFixed(1)}s` }} />;
}

/** Piksel bulut */
function Cloud({ top, scale, delay, dur, o }: { top: number; scale: number; delay: number; dur: number; o: number }) {
  return (
    <svg className="sk-cloud" viewBox="0 0 80 24" width={160 * scale} height={48 * scale} style={{ top: `${top}%`, animationDelay: `${-delay}s`, animationDuration: `${dur}s`, opacity: o }} shapeRendering="crispEdges">
      <path d="M8 16h8v-4h8V8h16V4h16v4h8v4h8v4h-8v4H16v-4Z" fill="currentColor" />
    </svg>
  );
}

/**
 * Ufuk: bütün pencerenin arkasındaki gökyüzü. Güneş/ay, yıldızlar, bulutlar ve üç katman basamaklı dağ.
 * Günün saatine göre (auto) ya da seçilen evreye göre renk alır. Animasyonlar yalnızca CSS'tir;
 * oyun açıkken, pencere gizliyken ve "hareketi azalt" açıkken durur (ufuk.css).
 */
function SkyBase() {
  const mode = useSkyMode();
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (mode !== "auto") return;
    const t = window.setInterval(() => setTick((v) => v + 1), 5 * 60_000);
    return () => window.clearInterval(t);
  }, [mode]);
  const phase: Phase = useMemo(() => (mode === "auto" ? phaseAt() : mode), [mode, tick]);
  const L = LOOKS[phase];
  const stars = useMemo(() => Array.from({ length: L.stars }, (_, i) => <Star key={i} i={i} seed={phase.length} />), [L.stars, phase]);

  const style = {
    "--sky-0": L.stops[0], "--sky-1": L.stops[1], "--sky-2": L.stops[2], "--sky-3": L.stops[3],
    "--sky-sun": L.sun, "--sky-glow": L.glow,
    "--sky-r1": L.ridges[0], "--sky-r2": L.ridges[1], "--sky-r3": L.ridges[2],
    "--sun-x": `${L.x}%`, "--sun-lift": `${L.lift}%`,
  } as React.CSSProperties;

  return (
    <div className="sky" data-phase={phase} style={style} aria-hidden="true">
      <div className="sk-grad" />
      <div className="sk-stars">{stars}</div>
      <svg className={L.moon ? "sk-sun moon" : "sk-sun"} viewBox="0 0 17 17" shapeRendering="crispEdges">
        {DISC.map((c) => <rect key={`${c.x}-${c.y}`} x={c.x} y={c.y} width="1" height="1" />)}
      </svg>
      {phase !== "night" && (
        <div className="sk-clouds">
          <Cloud top={14} scale={1.1} delay={20} dur={300} o={0.16} />
          <Cloud top={30} scale={0.8} delay={140} dur={380} o={0.12} />
          <Cloud top={8} scale={0.6} delay={230} dur={460} o={0.1} />
        </div>
      )}
      {RIDGES.map((d, i) => (
        <svg key={i} className={`sk-ridge r${i + 1}`} viewBox="0 0 2560 240" preserveAspectRatio="xMidYMax slice" shapeRendering="crispEdges">
          <path d={d} />
        </svg>
      ))}
      <div className="sk-veil" />
    </div>
  );
}

export const Sky = memo(SkyBase);
