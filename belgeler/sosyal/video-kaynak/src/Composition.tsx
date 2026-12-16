import React from "react";
import { AbsoluteFill, Img, Sequence, interpolate, spring, staticFile, useCurrentFrame, useVideoConfig, Easing } from "remotion";

const ORANGE = "#ff8a4c";
const FONT = "Inter, 'Segoe UI', Arial, sans-serif";

/** Yer tutucu arka plan: gerçek videoda senin oyun kaydın gelecek. */
const Background: React.FC = () => {
  const f = useCurrentFrame();
  return (
    <AbsoluteFill style={{ background: "linear-gradient(180deg,#14123a 0%,#58296e 50%,#e2557a 85%,#ff9a52 100%)" }}>
      {Array.from({ length: 14 }).map((_, i) => {
        const x = (i * 197) % 1080;
        const y = (((i * 331) % 1900) + f * (0.6 + (i % 3) * 0.4)) % 1920;
        return <div key={i} style={{ position: "absolute", left: x, top: y, width: 14, height: 14, background: "#fff", opacity: 0.12 + (i % 4) * 0.05 }} />;
      })}
      <div style={{ position: "absolute", bottom: 30, width: "100%", textAlign: "center", fontFamily: FONT, fontSize: 28, color: "#fff", opacity: 0.6 }}>(arkada senin oyun görüntün)</div>
    </AbsoluteFill>
  );
};

/** Köşeden yay gibi girip çıkan, süzülen kart + tıklama dalgası. */
const Card: React.FC<{ src: string; w: number; h: number; from: "left" | "right"; top: number; click: [number, number]; dur: number }> = ({ src, w, h, from, top, click, dur }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const inn = spring({ frame: f, fps, config: { damping: 13, stiffness: 110, mass: 0.8 } });
  const out = interpolate(f, [dur - 18, dur], [0, 1], { extrapolateLeft: "clamp", extrapolateRight: "clamp", easing: Easing.in(Easing.cubic) });
  const dir = from === "right" ? 1 : -1;
  const margin = 10;
  const rest = from === "right" ? 1080 - w - margin : margin;
  const x = rest + dir * (1 - inn) * (w + 80) + dir * out * (w + 80);
  const y = top + Math.sin(f / 14) * 12;
  const rot = (1 - inn) * dir * 6 + Math.sin(f / 22) * 0.8;
  // tıklama dalgaları: kart yerleştikten sonra her 28 karede bir
  const cf = f - 26;
  const phase = cf > 0 ? (cf % 42) / 42 : -1;
  return (
    <div style={{ position: "absolute", left: x, top: y, width: w, height: h, transform: `rotate(${rot}deg) scale(${0.9 + inn * 0.1})`, opacity: 1 - out * 0.3 }}>
      <Img src={staticFile(src)} style={{ width: w, height: h, display: "block" }} />
      {phase >= 0 && (
        <div style={{ position: "absolute", left: click[0] - 10 - phase * 40, top: click[1] - 10 - phase * 40, width: 20 + phase * 80, height: 20 + phase * 80, borderRadius: "50%", border: `5px solid ${ORANGE}`, opacity: 1 - phase }} />
      )}
    </div>
  );
};

const Caption: React.FC<{ n: number; text: string; dur: number }> = ({ n, text, dur }) => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const pop = spring({ frame: f, fps, config: { damping: 12 } });
  const out = interpolate(f, [dur - 10, dur], [1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  const chars = Math.floor(interpolate(f, [4, 4 + text.length * 1.4], [0, text.length], { extrapolateLeft: "clamp", extrapolateRight: "clamp" }));
  return (
    <div style={{ position: "absolute", top: 1450, width: "100%", display: "flex", alignItems: "center", justifyContent: "center", gap: 22, opacity: out, transform: `translateY(${(1 - pop) * 60}px)` }}>
      <div style={{ width: 84, height: 84, borderRadius: "50%", background: ORANGE, color: "#1b1030", fontFamily: FONT, fontWeight: 800, fontSize: 52, display: "grid", placeItems: "center", transform: `scale(${pop})` }}>{n}</div>
      <div style={{ fontFamily: FONT, fontWeight: 800, fontSize: 54, color: "#fff", textShadow: "0 4px 0 #14123a, 0 0 30px #14123a", WebkitTextStroke: "2px #14123a", paintOrder: "stroke fill" as any }}>{text.slice(0, chars)}<span style={{ opacity: f % 16 < 8 ? 1 : 0 }}>|</span></div>
    </div>
  );
};

const Title: React.FC = () => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const a = spring({ frame: f, fps, config: { damping: 11 } });
  const b = spring({ frame: f - 8, fps, config: { damping: 11 } });
  const out = interpolate(f, [72, 90], [1, 0], { extrapolateLeft: "clamp", extrapolateRight: "clamp" });
  return (
    <div style={{ position: "absolute", top: 240, width: "100%", textAlign: "center", fontFamily: FONT, color: "#fff", opacity: out, textShadow: "0 6px 0 #14123a" }}>
      <div style={{ fontSize: 120, fontWeight: 800, transform: `scale(${a})`, letterSpacing: -3 }}>West Client</div>
      <div style={{ fontSize: 66, fontWeight: 700, transform: `scale(${b})`, color: ORANGE }}>nasıl kullanılır?</div>
    </div>
  );
};

const Outro: React.FC = () => {
  const f = useCurrentFrame();
  const { fps } = useVideoConfig();
  const a = spring({ frame: f, fps, config: { damping: 10 } });
  const b = spring({ frame: f - 14, fps, config: { damping: 9 } });
  const pulse = 1 + Math.sin(f / 6) * 0.03;
  return (
    <div style={{ position: "absolute", top: 520, width: "100%", textAlign: "center", fontFamily: FONT }}>
      <Img src={staticFile("logo.svg")} style={{ width: 300, height: 300, transform: `scale(${a}) rotate(${(1 - a) * -20}deg)` }} />
      <div style={{ marginTop: 30, fontSize: 84, fontWeight: 800, color: "#fff", textShadow: "0 6px 0 #14123a", transform: `scale(${b})` }}>Ücretsiz indir</div>
      <div style={{ display: "inline-block", marginTop: 24, background: ORANGE, color: "#1b1030", fontSize: 64, fontWeight: 800, padding: "22px 64px", borderRadius: 999, transform: `scale(${b * pulse})` }}>westclient.app</div>
    </div>
  );
};

export const WestVideo: React.FC = () => {
  const f = useCurrentFrame();
  const bar = interpolate(f, [0, 840], [0, 1080]);
  return (
    <AbsoluteFill>
      <Background />
      <Sequence from={0} durationInFrames={90}><Title /></Sequence>
      <Sequence from={90} durationInFrames={210}>
        <Card src="c1.png" w={640} h={Math.round(640 * 166 / 700)} from="right" top={330} click={[307 * 640 / 700, 78 * 640 / 700]} dur={210} />
        <Caption n={1} text="Microsoft hesabınla giriş yap" dur={210} />
      </Sequence>
      <Sequence from={300} durationInFrames={210}>
        <Card src="c2.png" w={540} h={Math.round(540 * 402 / 700)} from="left" top={250} click={[397 * 540 / 700, 288 * 540 / 700]} dur={210} />
        <Caption n={2} text="Yeni paket oluştur" dur={210} />
      </Sequence>
      <Sequence from={510} durationInFrames={210}>
        <Card src="c3.png" w={620} h={Math.round(620 * 346 / 680)} from="right" top={200} click={[522 * 620 / 680, 176 * 620 / 680]} dur={210} />
        <Caption n={3} text="Modları Keşfet’ten ekle" dur={210} />
      </Sequence>
      <Sequence from={720} durationInFrames={120}><Outro /></Sequence>
      <div style={{ position: "absolute", bottom: 0, left: 0, width: bar, height: 10, background: ORANGE }} />
    </AbsoluteFill>
  );
};
