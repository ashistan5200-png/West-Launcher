import type { Wrapped } from "@/lib/types";
import { locale, tx } from "@/lib/i18n";

/** Özetin sayılardan çıkardığı her şey: ekran da paylaşım kartı da aynı sonuçları kullanır. */

export const num = (n: number, digits = 0) => n.toLocaleString(locale(), { maximumFractionDigits: digits });
/** Bundan az oynanmış yılın özeti çıkarılmaz (sn) */
export const MIN_TOTAL = 600;

export const hoursOf = (secs: number) => (secs >= 36000 ? Math.round(secs / 3600) : Math.round(secs / 360) / 10);

const DAY = 86400e3;
const key = (d: Date) => `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;

export interface Calendar {
  /** Pazartesiden başlayan haftalar; yıl dışında kalan günler null */
  weeks: ({ date: Date; secs: number } | null)[][];
  best: { date: Date; secs: number } | null;
  played: number;
  streak: number;
  max: number;
}

export function calendar(w: Wrapped): Calendar {
  const first = new Date(w.year, 0, 1, 12);
  const start = new Date(first.getTime() - ((first.getDay() + 6) % 7) * DAY);
  const weeks: Calendar["weeks"] = [];
  let best: Calendar["best"] = null, played = 0, streak = 0, run = 0;
  for (let d = start; d.getFullYear() <= w.year; d = new Date(d.getTime() + 7 * DAY)) {
    weeks.push(Array.from({ length: 7 }, (_, i) => {
      const date = new Date(d.getTime() + i * DAY);
      if (date.getFullYear() !== w.year) return null;
      const secs = w.days[key(date)] ?? 0;
      if (secs > 0) {
        played++;
        run++;
        streak = Math.max(streak, run);
        if (!best || secs > best.secs) best = { date, secs };
      } else run = 0;
      return { date, secs };
    }));
  }
  return { weeks, best, played, streak, max: (best as Calendar["best"])?.secs ?? 0 };
}

/** En yoğun saat; saat kaydı yoksa null */
export function peakHour(w: Wrapped): number | null {
  const max = Math.max(0, ...w.hours);
  return max > 0 ? w.hours.indexOf(max) : null;
}

export function hourMood(h: number): string {
  if (h >= 5 && h < 11) return tx("Herkes uyurken sen çoktan madendeydin.");
  if (h >= 11 && h < 17) return tx("Güneş tepedeyken Overworld seni bekliyordu.");
  if (h >= 17 && h < 22) return tx("Gün biter bitmez soluğu oyunda aldın.");
  return tx("Creeper'larla aynı saatlerde uyanıktın.");
}

/** Yürünen yol, bilinen bir mesafeyle */
export function distanceAs(km: number): string | null {
  const ladder: [number, (n: string) => string][] = [
    [40075, (n) => tx("Dünya'nın çevresini {0} kez dolaşırdın.", n)],
    [450, (n) => tx("İstanbul'dan Ankara'ya {0} kez giderdin.", n)],
    [42.195, (n) => tx("{0} maraton eder.", n)],
    [1.56, (n) => tx("Boğaz Köprüsü'nü {0} kez geçerdin.", n)],
  ];
  const hit = ladder.find(([len]) => km >= len);
  return hit ? hit[1](num(km / hit[0], km / hit[0] < 10 ? 1 : 0)) : null;
}

export type PersonaId = "miner" | "fighter" | "explorer" | "crafter" | "social" | "owl";

export const PERSONA: Record<PersonaId, { name: string; line: string }> = {
  miner: { name: tx("Madenci"), line: tx("Yüzeyde işin yok; asıl hayat Y −59'da.") },
  fighter: { name: tx("Savaşçı"), line: tx("Gece olunca kapıyı kilitlemedin, dışarı çıktın.") },
  explorer: { name: tx("Kâşif"), line: tx("Eve dönüş yolunu hiç merak etmedin.") },
  crafter: { name: tx("Zanaatkâr"), line: tx("Çalışma masası senin için bir mobilya değil, ev.") },
  social: { name: tx("Meydan insanı"), line: tx("Senin için Minecraft, içindeki insanlarla güzel.") },
  owl: { name: tx("Gece kuşu"), line: tx("Yatağın vardı; kullanmadın.") },
};

/** Saat başına yaptıklarının, sıradan bir oyuncuya göre en çok öne çıkanı */
export function persona(w: Wrapped): PersonaId {
  const s = w.stats, h = Math.max(s.secs / 3600, 0.5);
  const places = w.places.reduce((a, p) => a + p.secs, 0);
  const server = places ? w.places.filter((p) => p.server).reduce((a, p) => a + p.secs, 0) / places : 0;
  const all = w.hours.reduce((a, b) => a + b, 0);
  const night = all ? [23, 0, 1, 2, 3, 4].reduce((a, i) => a + (w.hours[i] ?? 0), 0) / all : 0;
  const score: Record<PersonaId, number> = {
    miner: s.mined / h / 350,
    fighter: s.kills / h / 30,
    explorer: s.distanceCm / 1e5 / h / 4.5,
    crafter: s.crafted / h / 120,
    social: server * 1.7,
    owl: night * 2.6,
  };
  // Kısa süreli dünya sayaçları tek bir maden gezisiyle şişmesin
  const known = Math.min(1, s.secs / 7200);
  for (const k of ["miner", "fighter", "explorer", "crafter"] as const) score[k] = Math.min(score[k], 3) * known;
  return (Object.keys(score) as PersonaId[]).reduce((a, b) => (score[b] > score[a] ? b : a), "explorer");
}
