import { useSyncExternalStore } from "react";

/** Gökyüzü teması: "auto" günün saatine göre değişir, diğerleri sabittir. */
export type SkyMode = "auto" | "dusk" | "night" | "dawn" | "day";
export const SKY_MODES: SkyMode[] = ["auto", "dusk", "night", "dawn", "day"];
const KEY = "west.sky";
const listeners = new Set<() => void>();

export function getSkyMode(): SkyMode {
  try {
    const v = localStorage.getItem(KEY) as SkyMode | null;
    if (v && SKY_MODES.includes(v)) return v;
  } catch { /* depolama yoksa varsayılan */ }
  return "auto";
}

export function setSkyMode(m: SkyMode) {
  try { localStorage.setItem(KEY, m); } catch { /* yoksay */ }
  listeners.forEach((f) => f());
}

export function useSkyMode(): SkyMode {
  return useSyncExternalStore(
    (cb) => { listeners.add(cb); return () => listeners.delete(cb); },
    getSkyMode,
    () => "auto" as SkyMode,
  );
}

/** Yerel saate göre gökyüzü evresi */
export function phaseAt(date = new Date()): Exclude<SkyMode, "auto"> {
  const h = date.getHours() + date.getMinutes() / 60;
  if (h >= 5 && h < 7.5) return "dawn";
  if (h >= 7.5 && h < 17) return "day";
  if (h >= 17 && h < 20.5) return "dusk";
  return "night";
}
