import { create } from "zustand";

/** Ashi'nin kenar yeri: `sel` seçicisiyle bulunan öğelerin `idx`'inci üst kenarı, `fx` kenar boyunca konum (0–1). null = ev (Ayarlar üstü). */
export interface Perch {
  sel: string;
  idx: number;
  fx: number;
}

interface PetState {
  enabled: boolean;
  sfx: boolean;
  perch: Perch | null;
  setSfx: (v: boolean) => void;
  setEnabled: (v: boolean) => void;
  setPerch: (p: Perch | null) => void;
}

const KEY = "west.ashiPet";

function load(): { enabled: boolean; sfx: boolean; perch: Perch | null } {
  try {
    const o = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    const p = o.perch;
    // Eski sürümde Oyna şeridine oturtulduysa eve dönsün (asıl düğmeyi kapatmasın)
    const ok = p && typeof p.sel === "string" && p.sel !== ".hm-strip" && Number.isFinite(p.idx) && Number.isFinite(p.fx);
    return { enabled: o.enabled !== false, sfx: o.sfx !== false, perch: ok ? { sel: p.sel, idx: p.idx, fx: p.fx } : null };
  } catch {
    return { enabled: true, sfx: true, perch: null };
  }
}

function save(s: { enabled: boolean; sfx: boolean; perch: Perch | null }) {
  try {
    localStorage.setItem(KEY, JSON.stringify({ enabled: s.enabled, sfx: s.sfx, perch: s.perch }));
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
  setSfx: (sfx) => {
    set({ sfx });
    save(get());
  },
  setPerch: (perch) => {
    set({ perch });
    save(get());
  },
}));
