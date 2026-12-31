import { create } from "zustand";

const SEEN = "west.wrapped.seen";

/** Özetin sezonu: aralıkta bu yıl, ocakta biten yıl; yılın geri kalanında null */
export function wrappedSeason(now = new Date()): number | null {
  if (now.getMonth() === 11) return now.getFullYear();
  if (now.getMonth() === 0) return now.getFullYear() - 1;
  return null;
}

const seenYear = () => {
  try { return Number(localStorage.getItem(SEEN)) || 0; } catch { return 0; }
};

interface WrappedState {
  open: boolean;
  /** Ana sayfadaki duyurunun kapatıldığı ya da özetin izlendiği son yıl */
  seen: number;
  show: () => void;
  hide: () => void;
  markSeen: (year: number) => void;
}

export const useWrapped = create<WrappedState>((set) => ({
  open: false,
  seen: seenYear(),
  show: () => set({ open: true }),
  hide: () => set({ open: false }),
  markSeen: (year) => {
    set({ seen: year });
    try { localStorage.setItem(SEEN, String(year)); } catch { /* gizli pencere vb. */ }
  },
}));
