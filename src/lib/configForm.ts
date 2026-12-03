/**
 * Mod ayar dosyalarını forma çevirir: options.txt, .properties, .cfg (Forge), .ini, .toml ve .json.
 * Metin dosyalarında yalnızca değiştirilen değerin kendisi yeniden yazılır; yorumlar, boşluklar ve
 * sıra olduğu gibi kalır. JSON dosyaları ayrıştırılıp aynı girintiyle yeniden yazılır.
 */

export type FieldType = "bool" | "number" | "text";

export interface Field {
  id: number;
  section: string;
  key: string;
  /** Formda gösterilen değer (tırnaksız) */
  value: string;
  type: FieldType;
  /** Ayarın hemen üstündeki yorum satırları */
  hint: string;
}

export interface ConfigForm {
  fields: Field[];
  /** Bir alanın yeni değeriyle dosyanın tamamı */
  set: (id: number, value: string) => string;
}

const NUM = /^-?\d+(\.\d+)?([eE][-+]?\d+)?$/;
const typeOf = (v: string): FieldType => (v === "true" || v === "false" ? "bool" : NUM.test(v) ? "number" : "text");

type Kind = "options" | "properties" | "cfg" | "ini" | "toml" | "json";

export function kindOf(path: string): Kind | null {
  const p = path.toLowerCase();
  if (/(^|\/)options(of)?\.txt$/.test(p)) return "options";
  if (p.endsWith(".properties")) return "properties";
  if (p.endsWith(".cfg")) return "cfg";
  if (p.endsWith(".ini") || p.endsWith(".conf")) return "ini";
  if (p.endsWith(".toml")) return "toml";
  if (p.endsWith(".json") || p.endsWith(".mcmeta")) return "json";
  return null;
}

interface Slot {
  line: number;
  /** Değerden önceki ve sonraki metin (anahtar, ayraç, satır sonu yorumu) */
  before: string;
  after: string;
  quote: "" | "\"" | "'";
}

/** Satır tabanlı biçimler */
function lineForm(text: string, kind: Exclude<Kind, "json">): ConfigForm | null {
  const eol = text.includes("\r\n") ? "\r\n" : "\n";
  const lines = text.split(/\r?\n/);
  const fields: Field[] = [];
  const slots: Slot[] = [];
  let section = "";
  const stack: string[] = [];
  let hint: string[] = [];

  lines.forEach((raw, i) => {
    const t = raw.trim();
    if (!t) { hint = []; return; }
    if (/^[#;!]/.test(t) || t.startsWith("//")) {
      hint.push(t.replace(/^(#+|;+|!+|\/\/)\s?/, ""));
      return;
    }
    if (kind === "cfg") {
      const open = t.match(/^"?([^"{]+?)"?\s*\{$/);
      if (open) { stack.push(open[1].trim()); section = stack.join(" › "); hint = []; return; }
      if (t === "}") { stack.pop(); section = stack.join(" › "); hint = []; return; }
    }
    if ((kind === "toml" || kind === "ini") && /^\[\[?[^\]]+\]\]?$/.test(t)) {
      section = t.replace(/^\[+|\]+$/g, "").trim();
      hint = [];
      return;
    }
    const sep = kind === "options" ? ":" : kind === "properties" ? /[=:]/ : "=";
    const at = typeof sep === "string" ? raw.indexOf(sep) : raw.search(sep);
    if (at <= 0) { hint = []; return; }
    let key = raw.slice(0, at).trim();
    let rest = raw.slice(at + 1);
    const lead = rest.match(/^\s*/)?.[0] ?? "";
    rest = rest.slice(lead.length);
    let value = rest;
    let after = "";
    let quote: Slot["quote"] = "";
    if (kind === "toml") {
      const q = rest[0];
      if (q === "\"" || q === "'") {
        // Kapanan tırnağı bul (çift tırnakta kaçışlı tırnağı atla)
        let j = 1;
        while (j < rest.length && !(rest[j] === q && (q === "'" || rest[j - 1] !== "\\"))) j++;
        if (j >= rest.length || rest.startsWith(q.repeat(3))) { hint = []; return; }
        quote = q;
        value = rest.slice(1, j);
        if (q === "\"") value = value.replace(/\\"/g, "\"").replace(/\\\\/g, "\\");
        after = q + rest.slice(j + 1);
      } else {
        const c = rest.indexOf("#");
        value = (c >= 0 ? rest.slice(0, c) : rest).trimEnd();
        after = rest.slice(value.length);
      }
      // Satırlara bölünmüş diziler ve iç içe tablolar: metin görünümünde düzenlenir
      if (!quote && (value.startsWith("[") || value.startsWith("{")) && !/[\]}]$/.test(value)) { hint = []; return; }
    } else {
      const trailing = rest.match(/\s*$/)?.[0] ?? "";
      value = rest.slice(0, rest.length - trailing.length);
      after = trailing;
    }
    if (kind === "cfg") key = key.replace(/^[BIDS]:/, "").replace(/^"|"$/g, "");
    if (kind === "toml") key = key.replace(/^["']|["']$/g, "");
    const id = fields.length;
    fields.push({ id, section, key, value, type: quote ? "text" : typeOf(value), hint: hint.join(" ") });
    slots.push({ line: i, before: raw.slice(0, at + 1) + lead, after, quote });
    hint = [];
  });

  if (!fields.length) return null;
  const set = (id: number, value: string) => {
    const s = slots[id];
    let v = value;
    if (s.quote === "\"") v = value.replace(/\\/g, "\\\\").replace(/"/g, "\\\"");
    if (s.quote === "'") v = value.replace(/'/g, "");
    if (kind === "toml" && !s.quote && fields[id].type === "text" && !/^[[{]/.test(value) && value !== "") {
      // Tırnaksız metin TOML'da geçersizdir
      v = JSON.stringify(value);
    }
    // Tırnaklı değerlerde `after` kapanan tırnakla başlar
    lines[s.line] = s.before + s.quote + v + s.after;
    fields[id] = { ...fields[id], value };
    return lines.join(eol);
  };
  return { fields, set };
}

/** JSON: iç içe nesneler "a › b" bölümlerine açılır; diziler tek satır JSON olarak düzenlenir */
function jsonForm(text: string): ConfigForm | null {
  let root: unknown;
  try { root = JSON.parse(text); } catch { return null; }
  if (!root || typeof root !== "object" || Array.isArray(root)) return null;
  const indent = text.match(/\n([ \t]+)\S/)?.[1] ?? "  ";
  const fields: Field[] = [];
  const paths: string[][] = [];
  const walk = (o: Record<string, unknown>, path: string[]) => {
    for (const [k, v] of Object.entries(o)) {
      if (v && typeof v === "object" && !Array.isArray(v)) { walk(v as Record<string, unknown>, [...path, k]); continue; }
      const type: FieldType = typeof v === "boolean" ? "bool" : typeof v === "number" ? "number" : "text";
      const value = typeof v === "string" ? v : JSON.stringify(v);
      fields.push({ id: fields.length, section: path.join(" › "), key: k, value, type, hint: "" });
      paths.push([...path, k]);
    }
  };
  walk(root as Record<string, unknown>, []);
  if (!fields.length) return null;
  const set = (id: number, value: string) => {
    const p = paths[id];
    let o = root as Record<string, unknown>;
    for (const k of p.slice(0, -1)) o = o[k] as Record<string, unknown>;
    const last = p[p.length - 1];
    const prev = o[last];
    let next: unknown = value;
    if (typeof prev === "boolean") next = value === "true";
    else if (typeof prev === "number") next = Number.isFinite(Number(value)) && value.trim() !== "" ? Number(value) : prev;
    else if (typeof prev !== "string") { try { next = JSON.parse(value); } catch { next = prev; } }
    o[last] = next;
    fields[id] = { ...fields[id], value };
    return JSON.stringify(root, null, indent) + (text.endsWith("\n") ? "\n" : "");
  };
  return { fields, set };
}

export function parseConfig(path: string, text: string): ConfigForm | null {
  const kind = kindOf(path);
  if (!kind) return null;
  return kind === "json" ? jsonForm(text) : lineForm(text, kind);
}

/** "renderDistance" / "render_distance" / "render-distance" → "Render distance" */
export function humanize(key: string): string {
  const s = key
    .replace(/^key_key\./, "").replace(/^key_/, "")
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[_\-.]+/g, " ")
    .trim()
    .toLowerCase();
  return s.charAt(0).toUpperCase() + s.slice(1);
}
