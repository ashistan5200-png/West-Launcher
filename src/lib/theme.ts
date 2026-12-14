import type { ThemeSettings } from "./types";

type RGB = [number, number, number];

const hexToRgb = (hex: string): RGB => {
  const h = hex.replace("#", "");
  const full = h.length === 3 ? h.split("").map((c) => c + c).join("") : h;
  const n = parseInt(full, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
};

const mix = (a: RGB, b: RGB, t: number): RGB =>
  a.map((v, i) => Math.round(v + (b[i] - v) * t)) as RGB;

/** WCAG göreli parlaklık — vurgu üzerindeki metin rengini seçmek için. */
const luminance = ([r, g, b]: RGB) => {
  const f = (c: number) => {
    const s = c / 255;
    return s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
  };
  return 0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b);
};

const css = (c: RGB) => `${c[0]} ${c[1]} ${c[2]}`;

/**
 * Tema motoru: tek bir vurgu renginden tüm ton paletini türetip CSS
 * değişkenlerine yazar. Bileşenler yalnızca `rgb(var(--accent) / α)` kullanır.
 */

export function applyTheme(t: ThemeSettings) {
  const root = document.documentElement;
  const base = hexToRgb(t.accent);
  const white: RGB = [255, 255, 255];
  const black: RGB = [0, 0, 0];

  root.style.setProperty("--accent", css(base));
  root.style.setProperty("--accent-hover", css(mix(base, white, 0.12)));
  root.style.setProperty("--accent-press", css(mix(base, black, 0.15)));
  root.style.setProperty("--accent-soft", css(mix(base, [26, 23, 58], 0.84)));
  root.style.setProperty("--on-accent", luminance(base) > 0.3 ? "16 18 21" : "240 241 243");
  root.style.setProperty("--blur", `${t.blur}px`);
  root.style.setProperty("--surface-alpha", String(t.opacity));
  // Cam paneller: opaklık ve bulanıklık ayarları doğrudan buna bağlanır
  root.style.setProperty("--glass-a", String(Math.min(0.92, Math.max(0.5, t.opacity - 0.22)).toFixed(2)));
  root.style.setProperty("--glass-blur", `${Math.max(6, t.blur + 8)}px`);

  root.dataset.density = t.density;
  root.dataset.effect = t.windowEffect;
  root.dataset.motion = t.reduceMotion ? "reduced" : "full";
}

/** Varsayılan vurgu: gün batımı güneşi (ember). */
export const DEFAULT_ACCENT = "#ff8a4c";
/** Eski varsayılanlar: yeni tasarıma geçerken bir kez yeni varsayılana çevrilir. */
export const LEGACY_DEFAULT_ACCENTS = ["#7fa7c9", "#e8a25c"];

export const ACCENT_PRESETS = [
  "#ff8a4c", // ember — gün batımı (varsayılan)
  "#ff5f86", // gül
  "#ffc552", // altın
  "#8f7cff", // alacakaranlık moru
  "#5ab4ff", // gün mavisi
  "#4fd6a0", // nane
  "#2fd0d0", // deniz
  "#d6cfff", // sis
  "#ff7a7a", // mercan
];
