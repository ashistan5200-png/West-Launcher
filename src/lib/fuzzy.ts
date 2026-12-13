/** Arama için harf sadeleştirme ve puanlama (komut paleti, listeler).
 *  Türkçe büyük/küçük harf ve şapkalar fark etmez: "İstanbul" = "istanbul", "şehir" = "sehir", "Größe" = "grosse". */

const MAP: Record<string, string> = {
  ı: "i", İ: "i", I: "i", ş: "s", Ş: "s", ğ: "g", Ğ: "g", ü: "u", Ü: "u", ö: "o", Ö: "o", ç: "c", Ç: "c", ß: "ss", æ: "ae", œ: "oe",
};

/** Tek karakteri sadeleştirir (uzunluk değişebilir: ß → ss) */
function foldChar(c: string): string {
  const m = MAP[c];
  if (m) return m;
  return c.toLowerCase().normalize("NFD").replace(/[̀-ͯ]/g, "");
}

export function fold(s: string): string {
  let out = "";
  for (const c of s) out += foldChar(c);
  return out;
}

/** Sadeleştirilmiş metin ve her harfinin özgün metindeki yeri [başlangıç, bitiş) (vurgulamak için) */
function foldWithMap(s: string): { f: string; map: [number, number][] } {
  let f = "";
  const map: [number, number][] = [];
  let i = 0;
  for (const c of s) {
    const x = foldChar(c);
    for (let k = 0; k < x.length; k++) {
      f += x[k];
      map.push([i, i + c.length]);
    }
    i += c.length;
  }
  return { f, map };
}

const isWordStart = (t: string, i: number) => i === 0 || /[\s\-_/.:·(]/.test(t[i - 1]);

export interface Match {
  score: number;
  /** Başlıkta vurgulanacak aralıklar [başlangıç, bitiş) — özgün metin üzerinde */
  ranges: [number, number][];
}

/** Tek bir sözcüğü metinde arar: baştan > sözcük başı > içinde > harf sırası */
function scoreToken(q: string, f: string): { score: number; at: number[] } | null {
  if (!q) return { score: 0, at: [] };
  const span = (from: number) => Array.from({ length: q.length }, (_, k) => from + k);
  if (f.startsWith(q)) return { score: 100 + (f.length === q.length ? 30 : 0), at: span(0) };
  // Sözcük başında geçiyor mu ("kalma" → "Hayatta Kalma")
  let idx = f.indexOf(q);
  const first = idx;
  while (idx > 0) {
    if (isWordStart(f, idx)) return { score: 80 - Math.min(idx, 20) * 0.2, at: span(idx) };
    idx = f.indexOf(q, idx + 1);
  }
  // Tek harfte yalnızca baştan/sözcük başından eşleşme: "a" her şeyin içinde geçer
  if (q.length < 2) return null;
  if (first > 0) return { score: 55 - Math.min(first, 30) * 0.3, at: span(first) };
  // Harf sırası: "hk26" → "Hayatta Kalma 26.2"; sözcük başlarına denk gelen harfler ödüllenir
  const at: number[] = [];
  let j = 0, gaps = 0, starts = 0;
  for (let i = 0; i < f.length && j < q.length; i++) {
    if (f[i] === q[j]) {
      if (at.length && i !== at[at.length - 1] + 1) gaps++;
      if (isWordStart(f, i)) starts++;
      at.push(i);
      j++;
    }
  }
  if (j < q.length) return null;
  // Çok dağınık eşleşmeler (ör. her harf başka yerde) gürültüdür
  if (gaps > Math.max(1, q.length / 2) && starts < q.length - 1) return null;
  return { score: 30 + starts * 6 - gaps * 3, at };
}

/** Sorguyu (birden çok sözcük olabilir) başlık ve anahtar sözcüklerle eşleştirir; uymazsa null */
export function match(query: string, title: string, keywords = ""): Match | null {
  const tokens = fold(query).trim().split(/\s+/).filter(Boolean);
  if (!tokens.length) return { score: 0, ranges: [] };
  const { f, map } = foldWithMap(title);
  const kw = fold(keywords);
  let score = 0;
  const hit = new Set<number>();
  for (const t of tokens) {
    const inTitle = scoreToken(t, f);
    const inKw = kw ? scoreToken(t, kw) : null;
    if (!inTitle && !inKw) return null;
    const a = inTitle?.score ?? -1;
    const b = inKw ? inKw.score * 0.7 : -1;
    if (a >= b && inTitle) {
      score += a;
      inTitle.at.forEach((i) => hit.add(i));
    } else score += b;
  }
  // Bütün sorgu başlığın başıyla birebir aynıysa ek puan
  const whole = fold(query).trim();
  if (f.startsWith(whole)) score += 20;
  score /= tokens.length;
  // Vurgu aralıkları (özgün metin üzerinde, bitişik harfler birleştirilir)
  const spans = [...hit].sort((x, y) => x - y).map((i) => map[i]);
  const ranges: [number, number][] = [];
  for (const [a, b] of spans) {
    const last = ranges[ranges.length - 1];
    if (last && a <= last[1]) last[1] = Math.max(last[1], b);
    else ranges.push([a, b]);
  }
  return { score, ranges };
}
