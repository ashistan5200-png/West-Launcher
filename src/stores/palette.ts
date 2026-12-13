import { create } from "zustand";

const KEY = "west.palette.recent";
const MAX_RECENT = 8;

function loadRecent(): string[] {
  try {
    const v = JSON.parse(localStorage.getItem(KEY) ?? "[]");
    return Array.isArray(v) ? v.filter((x): x is string => typeof x === "string").slice(0, MAX_RECENT) : [];
  } catch {
    return [];
  }
}

interface PaletteState {
  open: boolean;
  /** Açılırken kutuya yazılacak metin (ör. "/" ile açınca boş) */
  seed: string;
  /** Son çalıştırılan komutların kimlikleri, en yenisi önde */
  recent: string[];
  show: (seed?: string) => void;
  hide: () => void;
  toggle: () => void;
  remember: (id: string) => void;
}

/** Komut paleti (Ctrl+K): her yerden sayfa, instance, dünya, sunucu, ayar ve eylem */
export const usePalette = create<PaletteState>((set, get) => ({
  open: false,
  seed: "",
  recent: loadRecent(),
  show: (seed = "") => set({ open: true, seed }),
  hide: () => set({ open: false }),
  toggle: () => (get().open ? set({ open: false }) : set({ open: true, seed: "" })),
  remember: (id) => {
    const recent = [id, ...get().recent.filter((x) => x !== id)].slice(0, MAX_RECENT);
    set({ recent });
    try {
      localStorage.setItem(KEY, JSON.stringify(recent));
    } catch {
      /* yok say */
    }
  },
}));
