import { useShallow } from "zustand/react/shallow";
import { useInstances } from "@/stores/instances";
import { STAGE_LABEL } from "@/lib/format";
import { locale, tx } from "@/lib/i18n";

/** Oyna'ya basıldıktan oyun menüsüne kadar ve oyun sürerken bir instance'ın durumu */
export type LaunchPhase =
  /** Dosyalar, Java, mod yükleyici hazırlanıyor (oyun işlemi henüz yok) */
  | { kind: "prepare"; label: string; frac: number | null; detail: string | null }
  /** Oyun işlemi başladı, pencere/menü yükleniyor */
  | { kind: "boot"; mods: number | null; since: number }
  /** Oyun açık */
  | { kind: "playing"; since: number };

type Slice = Pick<ReturnType<typeof useInstances.getState>, "launching" | "running" | "progress" | "session">;

export function phaseOf(id: string, s: Slice): LaunchPhase | null {
  const ses = s.session[id];
  if (s.running[id] !== undefined) {
    // 0: başlangıç bilinmiyor (seçici her çağrıda aynı sonucu vermeli; Date.now() kullanılamaz)
    const since = ses?.startedAt ?? 0;
    return ses && !ses.ready ? { kind: "boot", mods: ses.mods, since } : { kind: "playing", since };
  }
  if (!s.launching[id]) return null;
  const p = s.progress[id];
  if (!p || p.stage === "done") return { kind: "prepare", label: tx("Hazırlanıyor"), frac: null, detail: null };
  const frac = p.total > 1 ? Math.min(1, Math.max(0, p.current / p.total)) : null;
  return {
    kind: "prepare",
    label: STAGE_LABEL[p.stage] ?? tx("Hazırlanıyor"),
    frac,
    detail: p.total > 1 ? `${p.current.toLocaleString(locale())} / ${p.total.toLocaleString(locale())}` : null,
  };
}

/** Bir instance'ın açılış/oyun durumu; yalnızca o instance değişince yeniden çizer */
export function useLaunchPhase(id: string | null | undefined): LaunchPhase | null {
  return useInstances(
    useShallow((s) => {
      if (!id) return null;
      const ph = phaseOf(id, s);
      // useShallow nesneyi alan alan karşılaştırır; kesir 0.5% adımla yuvarlanır ki her dosyada çizilmesin
      return ph && ph.kind === "prepare" && ph.frac !== null ? { ...ph, frac: Math.round(ph.frac * 200) / 200 } : ph;
    }),
  );
}

/** Oyun süresi: 4:05 ya da 1:02:05 */
export const clock = (secs: number) => {
  const h = Math.floor(secs / 3600), m = Math.floor((secs % 3600) / 60), x = Math.floor(secs % 60);
  return `${h ? `${h}:` : ""}${String(m).padStart(h ? 2 : 1, "0")}:${String(x).padStart(2, "0")}`;
};

/** Kısa durum metni (başlık çubuğu, kartlar) */
export function phaseText(ph: LaunchPhase, now = Date.now()): string {
  switch (ph.kind) {
    case "prepare":
      return ph.frac !== null ? `${ph.label} · %${Math.round(ph.frac * 100)}` : `${ph.label}…`;
    case "boot":
      return ph.mods ? tx("Oyun açılıyor · {0} mod", ph.mods) : tx("Oyun açılıyor…");
    case "playing":
      return ph.since ? clock(Math.max(0, (now - ph.since) / 1000)) : tx("Oyunda");
  }
}
