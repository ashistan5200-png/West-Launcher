import { create } from "zustand";
import { api, events, isTauri } from "@/lib/ipc";
import { listen } from "@tauri-apps/api/event";
import { useSettings } from "./settings";
import type { GameExit, Instance, NewInstance, Progress } from "@/lib/types";
import { errorText } from "@/lib/format";

const MAX_LOG = 5000;

/** İlerleme kaydı: son olayın zamanı da tutulur (takılı kalan kartlar bir süre sonra kaybolsun) */
export type TimedProgress = Progress & { at: number };

/** Oyun oturumu: açılıştan kapanışa; aşaması oyunun loglarından anlaşılır */
export interface GameSession {
  /** Oyun işleminin başladığı an (ms) */
  startedAt: number;
  /** Yüklenen mod sayısı (Fabric/Quilt bildirir) */
  mods: number | null;
  /** Oyun penceresi açıldı, menü yüklendi */
  ready: boolean;
}

/** Oyun hazır: ses motoru menüyle birlikte açılır (bütün sürüm ve yükleyicilerde aynı satır) */
const READY_RE = /Sound engine started|OpenAL initialized|Created: \d+x\d+x\d+ minecraft:textures\/atlas\/blocks\.png-atlas/;
const MODS_RE = /Loading (\d+) mods/;

interface InstancesState {
  instances: Instance[];
  /** İlk liste geldi mi: gelmeden "henüz instance yok" ya da "bulunamadı" denmesin */
  loaded: boolean;
  loadError: string | null;
  running: Record<string, number>; // id → pid
  launching: Record<string, boolean>;
  progress: Record<string, TimedProgress>;
  session: Record<string, GameSession>;
  logs: Record<string, { line: string; stderr: boolean }[]>;
  lastExit: Record<string, GameExit & { at: number }>;
  error: string | null;

  refresh: () => Promise<void>;
  create: (req: NewInstance) => Promise<Instance>;
  launch: (id: string, offlineName: string, joinServer?: string) => Promise<void>;
  kill: (id: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  clone: (id: string, name: string, includeWorlds: boolean) => Promise<void>;
  clearError: () => void;
  /** Hata ile yarıda kalan işin ilerleme kartını kaldır */
  clearProgress: (task: string) => void;
  bindEvents: () => Promise<() => void>;
}

let refreshSeq = 0;

export const useInstances = create<InstancesState>((set, get) => ({
  instances: [],
  loaded: false,
  loadError: null,
  running: {},
  launching: {},
  progress: {},
  session: {},
  logs: {},
  lastExit: {},
  error: null,

  refresh: async () => {
    if (!isTauri()) return set({ loaded: true });
    // Üst üste gelen yenilemelerde eski yanıt yenisinin üzerine yazmasın
    const mine = ++refreshSeq;
    try {
      const [instances, running] = await Promise.all([api.listInstances(), api.running()]);
      if (mine !== refreshSeq) return;
      const live = Array.isArray(running) ? running : [];
      set((s) => {
        // Launcher oyun açıkken başladıysa: oturum süresi Rust'tan, oyun büyük ihtimalle çoktan hazır
        const session = { ...s.session };
        for (const r of live) session[r.instanceId] ??= { startedAt: Date.now() - (r.uptimeSecs ?? 0) * 1000, mods: null, ready: true };
        for (const id of Object.keys(session)) if (!live.some((r) => r.instanceId === id) && !s.launching[id]) delete session[id];
        return {
          instances: Array.isArray(instances) ? instances : [],
          running: Object.fromEntries(live.map((r) => [r.instanceId, r.pid])),
          session,
          loaded: true,
          loadError: null,
        };
      });
    } catch (e) {
      set({ loaded: true, loadError: errorText(e) });
    }
  },

  create: async (req) => {
    const inst = await api.createInstance(req);
    await get().refresh();
    return inst;
  },

  launch: async (id, offlineName, joinServer) => {
    if (get().launching[id]) return;
    const startedAt = Date.now();
    // Oturum baştan açılır: oyunun ilk log satırları başlatma yanıtından önce gelebilir
    set((s) => ({
      launching: { ...s.launching, [id]: true },
      logs: { ...s.logs, [id]: [] },
      session: { ...s.session, [id]: { startedAt: Date.now(), mods: null, ready: false } },
      error: null,
    }));
    try {
      const pid = await api.launch(id, { offlineName, joinServer });
      // Oyun başlatma yanıtından önce kapandıysa (anında çökme) "çalışıyor" işareti takılı kalmasın
      const exited = get().lastExit[id];
      if (exited && exited.at >= startedAt) {
        set((s) => {
          const { [id]: _s, ...session } = s.session;
          const { [id]: _r, ...running } = s.running;
          return { session, running };
        });
        void get().refresh();
      } else {
        set((s) => ({ running: { ...s.running, [id]: pid }, session: { ...s.session, [id]: { ...(s.session[id] ?? { mods: null, ready: false }), startedAt: Date.now() } } }));
      }
    } catch (e) {
      set((s) => {
        const { [id]: _, ...session } = s.session;
        return { error: errorText(e), session };
      });
    } finally {
      set((s) => {
        const { [id]: _l, ...launching } = s.launching;
        const { [id]: _p, ...progress } = s.progress;
        return { launching, progress };
      });
    }
  },

  kill: async (id) => {
    await api.kill(id);
  },

  remove: async (id) => {
    await api.deleteInstance(id);
    await get().refresh();
  },

  clone: async (id, name, includeWorlds) => {
    await api.cloneInstance(id, name, includeWorlds);
    await get().refresh();
  },

  clearError: () => set({ error: null }),
  clearProgress: (task) =>
    set((s) => {
      if (!(task in s.progress)) return {};
      const { [task]: _, ...progress } = s.progress;
      return { progress };
    }),

  /** Rust olaylarını store'a bağlar; log satırları rAF ile toplu işlenir. */
  bindEvents: async () => {
    if (!isTauri()) return () => {};
    let pending: Record<string, { line: string; stderr: boolean }[]> = {};
    let raf = 0;
    const flush = () => {
      raf = 0;
      const batch = pending;
      pending = {};
      set((s) => {
        const logs = { ...s.logs };
        for (const [id, lines] of Object.entries(batch)) {
          const merged = (logs[id] ?? []).concat(lines);
          logs[id] = merged.length > MAX_LOG ? merged.slice(-MAX_LOG) : merged;
        }
        return { logs };
      });
    };

    const un = await Promise.all([
      // Kodla eklenen paketin modları arka planda indi: kartlar ve mod sayıları güncellensin
      listen<{ instanceId: string; error: string | null }>("pack-ready", () => {
        void get().refresh();
      }),
      // Oyun içi mod merkezi: "Uygula ve yeniden başlat" → değişiklikler uygulandı, aynı dünyaya/sunucuya geri aç
      listen<{ instanceId: string; join: string | null }>("live-relaunch", (e) => {
        const { instanceId, join } = e.payload;
        window.setTimeout(() => {
          void get().launch(instanceId, useSettings.getState().offlineName, join ?? undefined).catch(() => undefined);
        }, 400);
      }),
      // Mod merkezi yeni oturumu hazır komutla ya da arka planda açtı: "çalışıyor" durumunu güncelle
      listen<{ instanceId: string; pid: number }>("live-relaunched", (e) => {
        const { instanceId, pid } = e.payload;
        set((s) => ({ running: { ...s.running, [instanceId]: pid }, session: { ...s.session, [instanceId]: s.session[instanceId] ?? { startedAt: Date.now(), mods: null, ready: false } } }));
      }),
      events.onProgress((p) => set((s) => ({ progress: { ...s.progress, [p.task]: { ...p, at: Date.now() } } }))),
      events.onGameLog((l) => {
        // Açılış aşaması: mod sayısı ve "oyun hazır" anı (yalnızca değişince yazılır)
        const ses = get().session[l.instanceId];
        if (ses && !ses.ready) {
          const mods = ses.mods === null ? MODS_RE.exec(l.line) : null;
          const ready = READY_RE.test(l.line);
          if (mods || ready) {
            set((s) => {
              const cur = s.session[l.instanceId];
              if (!cur) return {};
              return { session: { ...s.session, [l.instanceId]: { ...cur, mods: mods ? Number(mods[1]) : cur.mods, ready: cur.ready || ready } } };
            });
          }
        }
        // Pencere gizli/küçükken kare çizilmez (flush bekler): birikim sınırlı kalsın
        const q = (pending[l.instanceId] ??= []);
        q.push({ line: l.line, stderr: l.stderr });
        if (q.length > MAX_LOG) q.splice(0, q.length - MAX_LOG);
        if (!raf) raf = requestAnimationFrame(flush);
      }),
      events.onGameExit((x) => {
        set((s) => {
          // Çalışma/oturum kaydını refresh() Rust'taki gerçek duruma göre düzeltir (yeniden başlatma devrinde yenisini silmesin)
          return { lastExit: { ...s.lastExit, [x.instanceId]: { ...x, at: Date.now() } } };
        });
        void get().refresh();
      }),
    ]);
    return () => un.forEach((f) => f());
  },
}));
