import { DISC, LOOKS, RIDGES, rand } from "@/components/Sky";
import { drawSkinFront } from "@/components/SkinThumb";
import type { Wrapped } from "@/lib/types";
import { tx } from "@/lib/i18n";
import { PERSONA, calendar, hoursOf, num, persona } from "./facts";

const DISPLAY = '"Bricolage Grotesque Variable", "Plus Jakarta Sans Variable", sans-serif';
const BODY = '"Plus Jakarta Sans Variable", system-ui, sans-serif';

const load = (src: string) => new Promise<HTMLImageElement | null>((ok) => {
  const img = new Image();
  img.onload = () => ok(img);
  img.onerror = () => ok(null);
  img.src = src;
});

/** Karakterin 3B portresi; çizilemezse null (kart düz çizimle sürer) */
async function portrait(skin: { dataUrl: string; slim: boolean }): Promise<HTMLCanvasElement | null> {
  try {
    const { SkinViewer } = await import("skinview3d");
    const v = new SkinViewer({ width: 620, height: 900, pixelRatio: 1, renderPaused: true, preserveDrawingBuffer: true, fov: 30, zoom: 0.86 });
    try {
      await v.loadSkin(skin.dataUrl, { model: skin.slim ? "slim" : "default" });
      v.globalLight.intensity = 2.4;
      v.cameraLight.intensity = 1.1;
      v.playerWrapper.rotation.y = 0.5;
      const s = v.playerObject.skin;
      s.rightArm.rotation.set(-2.75, 0, -0.32);
      s.leftArm.rotation.set(0.25, 0, 0.2);
      s.rightLeg.rotation.x = -0.24;
      s.leftLeg.rotation.x = 0.24;
      s.head.rotation.set(-0.1, -0.25, 0);
      v.render();
      const out = document.createElement("canvas");
      out.width = 620;
      out.height = 900;
      out.getContext("2d")!.drawImage(v.canvas, 0, 0);
      return out;
    } finally {
      v.dispose();
    }
  } catch {
    return null;
  }
}

/** Paylaşım kartı (1080×1920, hikâye ölçüsü). Dünya ve sunucu adları bilerek yazılmaz. */
export async function drawCard(cv: HTMLCanvasElement, w: Wrapped, player: string, skin: { dataUrl: string; slim: boolean }) {
  await Promise.all([document.fonts.load(`800 200px ${DISPLAY}`), document.fonts.load(`700 40px ${BODY}`)]).catch(() => {});
  const [img, hero] = await Promise.all([load(skin.dataUrl), portrait(skin)]);
  const g = cv.getContext("2d");
  if (!g) return;
  const W = 1080, H = 1920, L = LOOKS.dusk, M = 84;
  const sky = g.createLinearGradient(0, 0, 0, H);
  [0, 0.34, 0.66, 0.92].forEach((p, i) => sky.addColorStop(p, L.stops[i]));
  g.fillStyle = sky;
  g.fillRect(0, 0, W, H);
  const r = rand(4242);
  for (let i = 0; i < 90; i++) {
    g.fillStyle = `rgb(255 255 255 / ${0.25 + r() * 0.55})`;
    const s = r() < 0.15 ? 7 : 4;
    g.fillRect(r() * W, r() * 560, s, s);
  }
  // güneş ufka oturur
  const cell = 26, sx = 540, sy = 1130;
  g.save();
  g.shadowColor = `rgb(${L.glow} / .8)`;
  g.shadowBlur = 120;
  g.fillStyle = L.sun;
  g.fillRect(sx + 4 * cell, sy + 4 * cell, 9 * cell, 9 * cell);
  g.restore();
  g.fillStyle = L.sun;
  for (const c of DISC) g.fillRect(sx + c.x * cell, sy + c.y * cell, cell + 0.5, cell + 0.5);
  RIDGES.forEach((d, i) => {
    g.save();
    const k = [2.6, 2.3, 2][i];
    g.translate(-300 * (i + 1), H - 240 * k - [250, 170, 90][i]);
    g.scale(k, k);
    g.fillStyle = L.ridges[i];
    g.fill(new Path2D(d));
    g.fillRect(0, 239, 2560, 400);
    g.restore();
  });

  const text = (s: string, x: number, y: number, font: string, color: string, max = W - M * 2, align: CanvasTextAlign = "left") => {
    g.font = font;
    g.fillStyle = color;
    g.textAlign = align;
    let t = s;
    while (g.measureText(t).width > max && t.length > 2) t = `${t.replace(/…$/, "").slice(0, -1).trimEnd()}…`;
    g.fillText(t, x, y);
    return g.measureText(t).width;
  };
  const dim = "rgb(255 255 255 / .74)";
  if (player) text(player, M, 150, `800 60px ${DISPLAY}`, "#fff", 620);
  text(String(w.year), W - M, 150, `800 60px ${DISPLAY}`, "#fff", 300, "right");

  const total = num(hoursOf(w.total), w.total >= 36000 ? 0 : 1);
  const tw = text(total, M - 8, 420, `800 ${total.length > 5 ? 220 : 280}px ${DISPLAY}`, "#fff", 800);
  text(tx("saat"), M + tw + 18, 420, `700 64px ${DISPLAY}`, "#fff", W - M * 2 - tw - 18);
  text(tx("Minecraft'ta geçen yılım"), M, 490, `600 40px ${BODY}`, dim);

  const c = calendar(w), s = w.stats;
  const cells: [string, string][] = [
    [tx("Yılın paketi"), w.packs[0]?.name ?? ""],
    [tx("Ben bir"), PERSONA[persona(w)].name],
    [tx("Oynadığım gün"), num(c.played)],
    [tx("Yol"), s.distanceCm >= 5e4 ? `${num(s.distanceCm / 1e5)} km` : ""],
    [tx("En uzun seri"), tx("{0} gün", c.streak)],
    [tx("Ölüm"), s.secs > 0 ? num(s.deaths) : ""],
  ];
  cells.filter(([, v]) => v).forEach(([k, v], i) => {
    const x = M + (i % 2) * 470, y = 640 + Math.floor(i / 2) * 150;
    text(k, x, y, `600 32px ${BODY}`, dim, 430);
    text(v, x, y + 62, `800 58px ${DISPLAY}`, "#fff", 430);
  });

  if (hero) {
    g.save();
    g.shadowColor = "rgb(10 6 30 / .55)";
    g.shadowBlur = 50;
    g.shadowOffsetY = 24;
    g.drawImage(hero, 20, 1085, 540, 784);
    g.restore();
  } else if (img) {
    const small = document.createElement("canvas");
    small.width = 16;
    small.height = 32;
    const sg = small.getContext("2d")!;
    sg.imageSmoothingEnabled = false;
    drawSkinFront(sg, img, skin.slim);
    g.imageSmoothingEnabled = false;
    g.drawImage(small, 130, 1140, 320, 640);
  }
  text("West Client", W - M, 1750, `800 56px ${DISPLAY}`, "#fff", 520, "right");
  text("westclient.app", W - M, 1806, `600 36px ${BODY}`, dim, 520, "right");
}

export const toBase64 = (cv: HTMLCanvasElement) => new Promise<string>((ok, no) => cv.toBlob((b) => {
  if (!b) return no(new Error(tx("Kart çizilemedi")));
  const rd = new FileReader();
  rd.onload = () => ok(String(rd.result).split(",")[1]);
  rd.onerror = () => no(rd.error);
  rd.readAsDataURL(b);
}, "image/png"));
