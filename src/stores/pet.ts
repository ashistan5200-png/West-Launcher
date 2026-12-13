import { create } from "zustand";

/** Ashi'nin kenar yeri: `sel` seçicisiyle bulunan öğelerin `idx`'inci üst kenarı, `fx` kenar boyunca konum (0–1). null = ev (Ayarlar üstü). */
export interface Perch {
  sel: string;
  idx: number;
  fx: number;
}

interface PetState {
  enabled: boolean;
  perch: Perch | null;
  setEnabled: (v: boolean) => void;
  setPerch: (p: Perch | null) => void;
}

const KEY = "west.ashiPet";

function load(): { enabled: boolean; perch: Perch | null } {
  try {
    const o = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    const p = o.perch;
    const ok = p && typeof p.sel === "string" && Number.isFinite(p.idx) && Number.isFinite(p.fx);
    return { enabled: o.enabled !== false, perch: ok ? { sel: p.sel, idx: p.idx, fx: p.fx } : null };
  } catch {
    return { enabled: true, perch: null };
  }
}

function save(s: { enabled: boolean; perch: Perch | null }) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ enabled: s.enabled, perch: s.perch }));
  } catch {
    /* depolama yoksa sorun değil */
  }
}

export const usePet = create<PetState>((set, get) => ({
  ...load(),
  setEnabled: (enabled) => {
    set({ enabled });
    save(get());
  },
  setPerch: (perch) => {
    set({ perch });
    save(get());
  },
}));
