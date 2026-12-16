import { getLang, tx } from "@/lib/i18n";
export const formatDuration = (secs: number) => {
  if (secs < 60) return tx("{0} sn", secs);
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  return h ? tx("{0} sa {1} dk", h, m) : tx("{0} dk", m);
};

/** Tarih değerini (ISO metni, unix saniye/milisaniye ya da Date) güvenle çevirir; geçersizse null */
export const toDate = (v: string | number | Date | null | undefined): Date | null => {
  if (v === null || v === undefined || v === "") return null;
  const d = v instanceof Date ? v : typeof v === "number" ? new Date(v < 1e12 ? v * 1000 : v) : new Date(v);
  return Number.isFinite(d.getTime()) ? d : null;
};

/** "3 saat önce" — hiçbir girdide hata fırlatmaz; boşsa "Hiç oynanmadı", bozuksa "—" */
export const formatRelative = (v: string | number | null | undefined) => {
  if (v === null || v === undefined || v === "") return tx("Hiç oynanmadı");
  const d = toDate(v);
  if (!d) return "—";
  const diff = (Date.now() - d.getTime()) / 1000;
  if (diff < 60) return tx("Az önce");
  // Tarayıcının kendi dil kuralları: "dün", "yesterday", "gestern"; tekil/çoğul doğru
  const rtf = new Intl.RelativeTimeFormat(getLang(), { numeric: "auto" });
  const steps: [number, Intl.RelativeTimeFormatUnit][] = [[3600, "minute"], [86400, "hour"], [86400 * 7, "day"], [86400 * 30, "week"], [86400 * 365, "month"]];
  const size: Record<string, number> = { minute: 60, hour: 3600, day: 86400, week: 86400 * 7, month: 86400 * 30, year: 86400 * 365 };
  const unit = steps.find(([lim]) => diff < lim)?.[1] ?? "year";
  return rtf.format(-Math.floor(diff / size[unit]), unit);
};

/**
 * Kullanıcıya gösterilecek hata metni. Launcher'ın kendi mesajları zaten okunur Türkçe/çeviridir ve olduğu gibi
 * geçer; JavaScript iç hataları ("TypeError: …") ve ham ağ hataları anlaşılır bir cümleye çevrilir.
 */
export const errorText = (e: unknown): string => {
  const s = (e instanceof Error ? e.message : String(e ?? "")).replace(/^Error:\s*/, "").trim();
  if (!s || /^(TypeError|ReferenceError|SyntaxError|RangeError)\b|Cannot read propert|is not a function|is not defined|\[object /.test(s))
    return tx("Beklenmeyen bir sorun oldu. Tekrar dene; sürerse launcher'ı yeniden başlat.");
  if (/Failed to fetch|NetworkError|error sending request|connection (refused|reset|closed)|timed out|dns error/i.test(s))
    return tx("Bağlantı kurulamadı. İnternet bağlantını kontrol edip tekrar dene.");
  return s;
};

export const LOADER_LABEL: Record<string, string> = {
  vanilla: tx("Vanilla"),
  fabric: tx("Fabric"),
  quilt: tx("Quilt"),
  forge: tx("Forge"),
  neoforge: tx("NeoForge"),
};

export const STAGE_LABEL: Record<string, string> = {
  manifest: tx("Sürüm bilgisi alınıyor"),
  loader: tx("Mod yükleyici kuruluyor"),
  files: tx("Dosyalar indiriliyor"),
  java: tx("Java hazırlanıyor"),
  update: tx("İçerik güncelleniyor"),
  content: tx("Modlar kuruluyor"),
  import: tx("Aktarılıyor"),
  done: tx("Hazır"),
};

/** İndirme sayısı: "8,5 bin", "1,2 Mn" — "B" bayt gibi okunuyordu */
export const formatCount = (n: number) => {
  const short = (v: number, unit: string) => `${v.toFixed(1).replace(/\.0$/, "").replace(".", getLang() === "en" ? "." : ",")} ${unit}`;
  return n >= 1_000_000 ? short(n / 1_000_000, tx("Mn")) : n >= 1_000 ? short(n / 1_000, tx("bin")) : String(n);
};

/** Tarih biçimi: gün ("12 Aralık"), saat ("14:05") ya da ikisi; geçersizse boş metin */
export const formatDate = (v: string | number | Date | null | undefined, kind: "day" | "time" | "datetime" = "datetime") => {
  const d = toDate(v);
  if (!d) return "";
  const loc = getLang() === "tr" ? "tr-TR" : getLang() === "de" ? "de-DE" : "en-US";
  if (kind === "time") return d.toLocaleTimeString(loc, { hour: "2-digit", minute: "2-digit" });
  if (kind === "day") return d.toLocaleDateString(loc, { day: "numeric", month: "long", year: d.getFullYear() === new Date().getFullYear() ? undefined : "numeric" });
  return d.toLocaleString(loc, { day: "numeric", month: "short", year: d.getFullYear() === new Date().getFullYear() ? undefined : "numeric", hour: "2-digit", minute: "2-digit" });
};

/** Bayt → "12,4 MB" */
export const formatBytes = (n: number) => {
  if (!Number.isFinite(n) || n < 0) return "—";
  if (n < 1024) return `${Math.round(n)} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1048576).toFixed(n < 10 * 1048576 ? 1 : 0)} MB`;
};
