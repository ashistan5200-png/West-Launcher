/**
 * Arayüz hatalarının kaydı. Yakalanan her hata `launcher.log`'a düşer; kullanıcı "Hata paketi" ya da log paylaşımı
 * gönderdiğinde sorunun nerede çıktığını görebiliriz. Aynı hata tekrar tekrar yazılmaz, oturum başına üst sınır vardır.
 */
import { api, isTauri } from "@/lib/ipc";

const seen = new Map<string, number>();
let sent = 0;
const LIMIT = 40;

/** Hatanın kısa, okunur özeti: ad, mesaj ve yığının ilk satırları */
export function describeError(err: unknown, extra?: string): string {
  const e = err instanceof Error ? err : new Error(typeof err === "string" ? err : safeJson(err));
  const stack = (e.stack ?? "").split("\n").slice(1, 9).map((l) => l.trim()).filter(Boolean).join("\n  ");
  const comp = extra ? `\n  bileşen: ${extra.trim().split("\n").slice(0, 6).map((l) => l.trim()).join(" < ")}` : "";
  return `${e.name}: ${e.message}${stack ? `\n  ${stack}` : ""}${comp}`;
}

function safeJson(v: unknown): string {
  try {
    return JSON.stringify(v) ?? String(v);
  } catch {
    return String(v);
  }
}

export function reportError(where: string, err: unknown, extra?: string, level: "error" | "warn" = "error") {
  const text = `[${where}] ${describeError(err, extra)}`;
  const key = text.slice(0, 200);
  // Tarayıcının zararsız yerleşim bildirimi: günlüğü doldurmasın
  if (/ResizeObserver loop/.test(text)) return;
  const now = Date.now();
  if ((seen.get(key) ?? 0) > now - 15_000) return;
  if (seen.size > 200) for (const [k, t] of seen) if (t < now - 15_000) seen.delete(k);
  seen.set(key, now);
  console.error(text);
  if (!isTauri() || sent >= LIMIT) return;
  sent++;
  void api.logFrontend(level, `${location.hash || "#/"} ${text}`).catch(() => {});
}

/** Yakalanmayan hatalar ve reddedilen sözler de günlüğe yazılsın */
export function installGlobalErrorLog() {
  window.addEventListener("error", (e) => {
    // Kaynak yükleme hataları (kırık resim vb.) gürültü; yalnızca betik hataları
    if (!(e.error instanceof Error) && !e.message) return;
    reportError("yakalanmadı", e.error ?? e.message);
  });
  window.addEventListener("unhandledrejection", (e) => {
    reportError("söz", e.reason, undefined, "warn");
  });
}
