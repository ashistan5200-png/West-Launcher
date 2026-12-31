import { BufferAttribute, BufferGeometry, CanvasTexture, Color, Mesh, MeshLambertMaterial, NearestFilter, Sprite, SpriteMaterial } from "three";

/** Yıl özeti sahnesinin yapı taşları: blok örgüsü, yazı levhası, basit skin, rakamlar. */

export const smooth = (t: number) => { const x = Math.min(1, Math.max(0, t)); return x * x * (3 - 2 * x); };
export const clamp01 = (t: number) => Math.min(1, Math.max(0, t));
export const mix = (a: number, b: number, t: number) => a + (b - a) * t;
/** Hedefi hafifçe aşıp oturur */
export const backOut = (t: number) => { const x = clamp01(t) - 1; return 1 + 2.4 * x * x * x + 1.4 * x * x; };
export const bounceOut = (t: number) => {
  let x = clamp01(t);
  if (x < 1 / 2.75) return 7.5625 * x * x;
  if (x < 2 / 2.75) return 7.5625 * (x -= 1.5 / 2.75) * x + 0.75;
  if (x < 2.5 / 2.75) return 7.5625 * (x -= 2.25 / 2.75) * x + 0.9375;
  return 7.5625 * (x -= 2.625 / 2.75) * x + 0.984375;
};

export const hash = (x: number, y: number, z = 0) => {
  let h = Math.imul(x | 0, 374761393) + Math.imul(y | 0, 668265263) + Math.imul(z | 0, 2147483647 ^ 0x5bd1e995);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
};

export function noise(x: number, y: number) {
  const X = Math.floor(x), Y = Math.floor(y), u = smooth(x - X), v = smooth(y - Y);
  return mix(mix(hash(X, Y), hash(X + 1, Y), u), mix(hash(X, Y + 1), hash(X + 1, Y + 1), u), v);
}

export interface Block { x: number; y: number; z: number; c: string; /** Renk oynaması */ j?: number }

const FACES: [number[], number[][]][] = [
  [[1, 0, 0], [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]]],
  [[-1, 0, 0], [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]]],
  [[0, 1, 0], [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]]],
  [[0, -1, 0], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]],
  [[0, 0, 1], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]]],
  [[0, 0, -1], [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]]],
];

/** Blokları tek örgüde birleştirir; komşusu dolu yüzler çizilmez, köşeler komşulara göre kararır */
export function blockGeometry(blocks: Block[], solid: (x: number, y: number, z: number) => boolean, size = 1): BufferGeometry {
  const pos: number[] = [], nor: number[] = [], col: number[] = [], idx: number[] = [];
  const c = new Color();
  for (const b of blocks) {
    c.set(b.c);
    const k = 1 + (hash(b.x, b.y, b.z) - 0.5) * (b.j ?? 0.14);
    for (const [n, quad] of FACES) {
      if (solid(b.x + n[0], b.y + n[1], b.z + n[2])) continue;
      const at = pos.length / 3, ao: number[] = [];
      for (const q of quad) {
        pos.push((b.x + q[0]) * size, (b.y + q[1]) * size, (b.z + q[2]) * size);
        nor.push(n[0], n[1], n[2]);
        // köşeye değen üç komşu
        const d = q.map((v, i) => (n[i] ? n[i] : v ? 1 : -1));
        const ax = [0, 1, 2].filter((i) => !n[i]);
        const one = [...n], two = [...n];
        one[ax[0]] = d[ax[0]];
        two[ax[1]] = d[ax[1]];
        const s1 = solid(b.x + one[0], b.y + one[1], b.z + one[2]), s2 = solid(b.x + two[0], b.y + two[1], b.z + two[2]), s3 = solid(b.x + d[0], b.y + d[1], b.z + d[2]);
        const a = s1 && s2 ? 3 : +s1 + +s2 + +s3;
        ao.push(a);
        const f = k * [1, 0.84, 0.7, 0.56][a];
        col.push(c.r * f, c.g * f, c.b * f);
      }
      if (ao[0] + ao[2] > ao[1] + ao[3]) idx.push(at + 1, at + 2, at + 3, at + 1, at + 3, at);
      else idx.push(at, at + 1, at + 2, at, at + 2, at + 3);
    }
  }
  const g = new BufferGeometry();
  g.setAttribute("position", new BufferAttribute(new Float32Array(pos), 3));
  g.setAttribute("normal", new BufferAttribute(new Float32Array(nor), 3));
  g.setAttribute("color", new BufferAttribute(new Float32Array(col), 3));
  g.setIndex(idx);
  g.computeBoundingSphere();
  return g;
}

export const blockMat = new MeshLambertMaterial({ vertexColors: true });

/** Bağımsız bir yapı (ağaç, ev…): yalnızca kendi blokları birbirini örter */
export function build(blocks: Block[], size = 1): Mesh {
  const set = new Set(blocks.map((b) => `${b.x},${b.y},${b.z}`));
  const m = new Mesh(blockGeometry(blocks, (x, y, z) => set.has(`${x},${y},${z}`), size), blockMat);
  m.castShadow = m.receiveShadow = true;
  return m;
}

const FONT: Record<string, string[]> = {
  "0": ["01110", "11011", "11011", "11011", "11011", "11011", "01110"],
  "1": ["00110", "01110", "00110", "00110", "00110", "00110", "01111"],
  "2": ["01110", "11011", "00011", "00110", "01100", "11000", "11111"],
  "3": ["11110", "00011", "00011", "01110", "00011", "00011", "11110"],
  "4": ["00111", "01111", "11011", "11011", "11111", "00011", "00011"],
  "5": ["11111", "11000", "11110", "00011", "00011", "11011", "01110"],
  "6": ["01110", "11000", "11000", "11110", "11011", "11011", "01110"],
  "7": ["11111", "00011", "00110", "00110", "01100", "01100", "01100"],
  "8": ["01110", "11011", "11011", "01110", "11011", "11011", "01110"],
  "9": ["01110", "11011", "11011", "01111", "00011", "00011", "01110"],
};

/** Sayıyı blok yerlerine çevirir; genişlik ortalanmış */
export function digits(n: number): { x: number; y: number; d: number }[] {
  const s = String(n), out: { x: number; y: number; d: number }[] = [], w = s.length * 6 - 1;
  [...s].forEach((ch, d) => FONT[ch]?.forEach((row, r) => [...row].forEach((v, x) => { if (v === "1") out.push({ x: d * 6 + x - w / 2 + 0.5, y: 6 - r, d }); })));
  return out;
}

const UI = '"Plus Jakarta Sans Variable", system-ui, sans-serif';

/** Yazı levhası: isim etiketi, saat, kilometre. Her zaman kameraya bakar. */
export function label(text: string, o: { height?: number; bg?: string; color?: string } = {}): Sprite {
  const cv = document.createElement("canvas"), g = cv.getContext("2d")!, font = `700 44px ${UI}`;
  g.font = font;
  const w = Math.ceil(g.measureText(text).width) + (o.bg ? 44 : 12);
  cv.width = w;
  cv.height = 68;
  g.font = font;
  if (o.bg) {
    g.fillStyle = o.bg;
    g.beginPath();
    g.roundRect(0, 0, w, 68, 20);
    g.fill();
  }
  g.fillStyle = o.color ?? "#fff";
  g.textAlign = "center";
  g.textBaseline = "middle";
  g.fillText(text, w / 2, 36);
  const s = new Sprite(new SpriteMaterial({ map: new CanvasTexture(cv), transparent: true, depthWrite: false, fog: false }));
  const h = o.height ?? 0.6;
  s.scale.set((h * w) / 68, h, 1);
  return s;
}

/** Skini bilinmeyen arkadaş için addan üretilen sade görünüm */
export function plainSkin(name: string): HTMLCanvasElement {
  const h = (k: number) => hash([...name].reduce((a, c) => a * 31 + c.charCodeAt(0), 7) | 0, k);
  const pick = <T,>(k: number, v: T[]) => v[Math.floor(h(k) * v.length)];
  const cv = document.createElement("canvas");
  cv.width = cv.height = 64;
  const g = cv.getContext("2d")!;
  const box = (c: string, x: number, y: number, w: number, hh: number) => { g.fillStyle = c; g.fillRect(x, y, w, hh); };
  const skin = pick(1, ["#e8b893", "#c98f68", "#8d5b3d", "#f0c9a8"]), hair = pick(2, ["#2b1d1a", "#6b3f23", "#c98b3c", "#1c1a2c", "#8c3b2e"]);
  const shirt = pick(3, ["#5ee2d6", "#ff8a4c", "#8f7cff", "#ffc552", "#e9778c", "#66b0e6"]), legs = pick(4, ["#2b2f6b", "#3a2a4f", "#23405f"]);
  box(skin, 0, 0, 32, 16);
  box(hair, 0, 0, 24, 8);
  box(hair, 0, 8, 32, 3);
  box(hair, 24, 8, 8, 7);
  box("#fff", 9, 12, 2, 1);
  box("#fff", 13, 12, 2, 1);
  box("#241a3a", 10, 12, 1, 1);
  box("#241a3a", 13, 12, 1, 1);
  box(shirt, 16, 16, 24, 16);
  for (const [x, y] of [[40, 16], [32, 48]]) { box(shirt, x, y, 16, 9); box(skin, x, y + 9, 16, 7); box(skin, x + 8, y, 4, 4); }
  for (const [x, y] of [[0, 16], [16, 48]]) { box(legs, x, y, 16, 13); box("#1b1632", x, y + 13, 16, 3); }
  return cv;
}

export function pixelTexture(cv: HTMLCanvasElement) {
  const t = new CanvasTexture(cv);
  t.magFilter = t.minFilter = NearestFilter;
  return t;
}
