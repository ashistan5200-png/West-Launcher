import React from "react";
import { AbsoluteFill, Audio, Img, Sequence, Easing, continueRender, delayRender, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig } from "remotion";

const ORANGE = "#ff8a4c";
const HEAD = "WestHead", BODY = "WestBody";

const fontHandle = delayRender("fonts");
Promise.all(
  [[HEAD, "bricolage-grotesque-800.ttf"], [BODY, "plus-jakarta-sans-700.ttf"]].map(async ([n, f]) => {
    const face = new FontFace(n, `url(${staticFile(f)})`);
    await face.load();
    document.fonts.add(face);
  }),
).then(() => continueRender(fontHandle));

export type Rect = [number, number, number, number];
export type Scene = {
  cap: string; vo: string; frames: number; img?: string | null; a: Rect; b: Rect;
  click?: [number, number] | null; kind?: "hook" | "title" | "list" | "keys" | "outro";
  title?: string; items?: string[]; keys?: string[]; step?: number;
};
export type Props = { scenes: Scene[]; iw: number; ih: number };

const clamp = { extrapolateLeft: "clamp", extrapolateRight: "clamp" } as const;

const Sky: React.FC = () => {
  const f = useCurrentFrame();
  return (
    <AbsoluteFill style={{ background: "linear-gradient(180deg,#0f0d30 0%,#14123a 38%,#58296e 70%,#e2557a 90%,#ff9a52 100%)" }}>
      {Array.from({ length: 46 }).map((_, i) => {
        const x = (i * 197 + (i % 5) * 41) % 1080;
        const y = (i * 331) % 1400;
        const size = i % 7 === 0 ? 10 : 6;
        const tw = 0.25 + 0.35 * Math.abs(Math.sin((f + i * 13) / 28));
        return <div key={i} style={{ position: "absolute", left: x, top: (y - f * (0.15 + (i % 3) * 0.1) + 1400) % 1400, width: size, height: size, background: "#fff", opacity: tw }} />;
      })}
      {/* piksel dağ silueti */}
      {Array.from({ length: 30 }).map((_, i) => {
        const h = 60 + ((i * 53) % 7) * 22;
        return <div key={i} style={{ position: "absolute", left: i * 36, bottom: 0, width: 36, height: h, background: "#14123a", opacity: 0.85 }} />;
      })}
    </AbsoluteFill>
  );
};

/** *yıldızlı* kelimeler turuncu; kelimeler sırayla zıplayarak girer. */
const Words: React.FC<{ text: string; size: number }> = ({ text, size }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  let on = false;
  const words = text.split(" ").map((w) => {
    const starts = w.includes("*") && !on;
    const hot = on || starts;
    const stars = (w.match(/\*/g) || []).length;
    if (stars % 2 === 1) on = !on;
    return { w: w.replace(/\*/g, ""), hot };
  });
  return (
    <div style={{ display: "flex", flexWrap: "wrap", justifyContent: "center", columnGap: size * 0.26, rowGap: 0, padding: "0 70px", fontFamily: HEAD, fontSize: size, lineHeight: 1.08 }}>
      {words.map((x, i) => {
        const p = spring({ frame: f - i * 2.5, fps, config: { damping: 13, stiffness: 190, mass: 0.7 } });
        return (
          <span key={i} style={{ display: "inline-block", color: x.hot ? ORANGE : "#fff", opacity: Math.min(1, p * 1.4), transform: `translateY(${(1 - p) * 50}px) scale(${0.8 + p * 0.2})`, textShadow: "0 6px 0 #0b0924, 0 0 40px rgba(11,9,36,0.8)" }}>{x.w}</span>
        );
      })}
    </div>
  );
};

const Cursor: React.FC<{ x: number; y: number; press: number }> = ({ x, y, press }) => (
  <svg width="72" height="86" viewBox="0 0 24 29" style={{ position: "absolute", left: x - 6, top: y - 4, transform: `scale(${1 - press * 0.18})`, filter: "drop-shadow(0 8px 10px rgba(0,0,0,.55))" }}>
    <path d="M2 1.5 L2 23 L7.6 17.8 L11.4 26.6 L15.6 24.8 L11.8 16.2 L19.6 16 Z" fill="#fff" stroke="#14123a" strokeWidth="1.6" strokeLinejoin="round" />
  </svg>
);

/** Ekran görüntüsü penceresi: a dikdörtgeninden b dikdörtgenine "kamera" yaklaşması. */
const Shot: React.FC<{ s: Scene; iw: number; ih: number }> = ({ s, iw, ih }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const t = interpolate(f, [6, Math.min(s.frames - 8, 40)], [0, 1], { ...clamp, easing: Easing.inOut(Easing.cubic) });
  const r = s.a.map((v, i) => v + (s.b[i] - v) * t) as Rect;
  const drift = 1 + interpolate(f, [0, s.frames], [0, 0.04]);
  const W = 1000;
  const H = 940;
  const k = Math.max(Math.min(W / r[2], H / r[3]), H / ih) * drift;
  const fit = (c: number, view: number, img: number) => {
    const size = img * k;
    const off = view / 2 - c * k;
    return size <= view ? (view - size) / 2 : Math.min(0, Math.max(view - size, off));
  };
  const ox = fit(r[0] + r[2] / 2, W, iw);
  const oy = fit(r[1] + r[3] / 2, H, ih);
  const enter = spring({ frame: f, fps, config: { damping: 15, stiffness: 130 } });
  const clickAt = Math.min(s.frames - 16, 40);
  const glide = interpolate(f, [10, clickAt], [0, 1], { ...clamp, easing: Easing.out(Easing.cubic) });
  const press = interpolate(f, [clickAt - 2, clickAt, clickAt + 6], [0, 1, 0], clamp);
  const ring = interpolate(f, [clickAt, clickAt + 16], [0, 1], clamp);
  const cx = s.click ? ox + s.click[0] * k : 0;
  const cy = s.click ? oy + s.click[1] * k : 0;
  return (
    <div style={{ position: "absolute", left: 40, top: 1080 - H / 2, width: W, height: H, perspective: 1600 }}>
      <div style={{ width: W, height: H, borderRadius: 36, overflow: "hidden", position: "relative", background: "#14123a", border: "3px solid rgba(255,255,255,0.22)", boxShadow: "0 40px 90px rgba(8,6,28,0.65)", transform: `rotateX(${(1 - enter) * 18 + 3}deg) rotateY(${Math.sin(f / 30) * 3}deg) scale(${0.86 + enter * 0.14})` }}>
        <Img src={staticFile(s.img!)} style={{ position: "absolute", left: ox, top: oy, width: iw * k, height: ih * k, maxWidth: "none" }} />
        {s.click && f >= clickAt && (
          <div style={{ position: "absolute", left: cx - 20 - ring * 70, top: cy - 20 - ring * 70, width: 40 + ring * 140, height: 40 + ring * 140, borderRadius: "50%", border: `8px solid ${ORANGE}`, opacity: 1 - ring }} />
        )}
        {s.click && <Cursor x={interpolate(glide, [0, 1], [W * 0.85, cx])} y={interpolate(glide, [0, 1], [H * 0.95, cy])} press={press} />}
      </div>
      {s.click && <Sequence from={clickAt}><Audio src={staticFile("click.wav")} /></Sequence>}
    </div>
  );
};

const Keys: React.FC<{ keys: string[]; top: number }> = ({ keys, top }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  return (
    <div style={{ position: "absolute", top, width: "100%", display: "flex", justifyContent: "center", gap: 36 }}>
      {keys.map((k, i) => {
        const p = spring({ frame: f - i * 5, fps, config: { damping: 11 } });
        const down = interpolate(f, [16 + i * 3, 19 + i * 3, 30, 34], [0, 14, 14, 0], clamp);
        return (
          <div key={k} style={{ minWidth: 210, padding: "0 40px", height: 210, borderRadius: 40, background: "#fff", color: "#14123a", fontFamily: HEAD, fontSize: 92, display: "grid", placeItems: "center", boxShadow: `0 ${22 - down}px 0 ${ORANGE}, 0 40px 60px rgba(8,6,28,.5)`, transform: `translateY(${down}px) scale(${p})` }}>{k}</div>
        );
      })}
    </div>
  );
};

const Title: React.FC<{ title: string }> = ({ title }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const a = spring({ frame: f, fps, config: { damping: 9, stiffness: 140 } });
  const b = spring({ frame: f - 8, fps, config: { damping: 12 } });
  return (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", gap: 40 }}>
      <Img src={staticFile("logo.svg")} style={{ width: 380, height: 380, transform: `scale(${a}) rotate(${(1 - a) * -30}deg)` }} />
      <div style={{ fontFamily: HEAD, fontSize: 130, color: "#fff", transform: `translateY(${(1 - b) * 80}px)`, opacity: b, textShadow: "0 8px 0 #0b0924" }}>West Client</div>
      <div style={{ fontFamily: BODY, fontSize: 60, color: "#1b1030", background: ORANGE, padding: "18px 52px", borderRadius: 999, transform: `scale(${b})` }}>{title}</div>
    </AbsoluteFill>
  );
};

const List: React.FC<{ items: string[] }> = ({ items }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  return (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", gap: 46 }}>
      {items.map((it, i) => {
        const p = spring({ frame: f - i * 17 + 4, fps, config: { damping: 11 } });
        return (
          <div key={it} style={{ width: 820, padding: "46px 0", textAlign: "center", borderRadius: 999, fontFamily: HEAD, fontSize: 78, color: "#fff", background: "rgba(255,255,255,0.12)", border: "3px solid rgba(255,255,255,0.25)", transform: `translateX(${(1 - p) * (i % 2 ? 1100 : -1100)}px)` }}>
            <span style={{ color: ORANGE }}>✓ </span>{it}
          </div>
        );
      })}
    </AbsoluteFill>
  );
};

const Outro: React.FC<{ cap: string }> = ({ cap }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const a = spring({ frame: f, fps, config: { damping: 10 } });
  const b = spring({ frame: f - 10, fps, config: { damping: 11 } });
  return (
    <AbsoluteFill style={{ alignItems: "center", justifyContent: "center", gap: 46 }}>
      <Img src={staticFile("logo.svg")} style={{ width: 340, height: 340, transform: `scale(${a})` }} />
      <div style={{ fontFamily: HEAD, fontSize: 134, color: "#fff", transform: `scale(${a})`, textShadow: "0 8px 0 #0b0924" }}>West Client</div>
      <div style={{ fontFamily: BODY, fontSize: 56, color: "#1b1030", background: ORANGE, padding: "26px 66px", borderRadius: 999, transform: `scale(${b * (1 + Math.sin(f / 5) * 0.03)})` }}>westclient.app</div>
      <div style={{ width: "100%", opacity: b }}><Words text={cap} size={62} /></div>
    </AbsoluteFill>
  );
};

const SceneView: React.FC<{ s: Scene; iw: number; ih: number; first: boolean }> = ({ s, iw, ih, first }) => {
  const f = useCurrentFrame();
  const punch = interpolate(f, [0, 7], [first ? 1 : 1.07, 1], { ...clamp, easing: Easing.out(Easing.cubic) });
  const card = s.kind === "title" || s.kind === "list" || s.kind === "outro";
  return (
    <AbsoluteFill style={{ transform: `scale(${punch})` }}>
      {s.kind === "title" && <Title title={s.title!} />}
      {s.kind === "list" && <List items={s.items!} />}
      {s.kind === "outro" && <Outro cap={s.cap} />}
      {!card && (
        <>
          <div style={{ position: "absolute", top: 170, width: "100%", height: 380, display: "flex", alignItems: "center", justifyContent: "center" }}>
            <Words text={s.cap} size={s.kind === "hook" ? 100 : 88} />
          </div>
          {s.step && (
            <div style={{ position: "absolute", top: 100, left: 0, width: "100%", display: "flex", justifyContent: "center", gap: 14 }}>
              {[1, 2, 3, 4, 5, 6].map((n) => <div key={n} style={{ width: n === s.step ? 90 : 26, height: 26, borderRadius: 13, background: n <= s.step! ? ORANGE : "rgba(255,255,255,.25)" }} />)}
            </div>
          )}
          {s.kind === "keys" ? <Keys keys={s.keys!} top={880} /> : <Shot s={s} iw={iw} ih={ih} />}
          {s.kind !== "keys" && s.keys && <Keys keys={s.keys} top={1340} />}
          <div style={{ position: "absolute", top: 1630, width: "100%", display: "flex", justifyContent: "center", alignItems: "center", gap: 18, fontFamily: HEAD, fontSize: 40, color: "#fff", opacity: 0.85 }}>
            <Img src={staticFile("logo.svg")} style={{ width: 62, height: 62 }} />West Client
          </div>
        </>
      )}
      <Audio src={staticFile(s.vo)} />
      {!first && <Audio src={staticFile("whoosh.wav")} volume={0.35} />}
    </AbsoluteFill>
  );
};

export const total = (p: Props) => p.scenes.reduce((n, s) => n + s.frames, 0);

export const WestVideo: React.FC<Props> = ({ scenes, iw, ih }) => {
  const { durationInFrames } = useVideoConfig();
  let at = 0;
  return (
    <AbsoluteFill>
      <Sky />
      {scenes.map((s, i) => {
        const from = at;
        at += s.frames;
        return (
          <Sequence key={i} from={from} durationInFrames={s.frames}>
            <SceneView s={s} iw={iw} ih={ih} first={i === 0} />
          </Sequence>
        );
      })}
      <Audio src={staticFile("music.mp3")} loop volume={(f) => interpolate(f, [0, 15, durationInFrames - 30, durationInFrames - 1], [0.05, 0.13, 0.13, 0], clamp)} />
      <div style={{ position: "absolute", bottom: 0, left: 0, height: 10, background: ORANGE, width: `${(useCurrentFrame() / durationInFrames) * 100}%` }} />
    </AbsoluteFill>
  );
};
