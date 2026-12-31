// Arayüzdeki her Türkçe metnin İngilizce ve Almanca karşılığı var mı? Eksik varsa listeler ve hata koduyla çıkar.
//   node scripts/check-i18n.mjs
import { readFileSync, readdirSync } from "node:fs";
import { join } from "node:path";

const files = (dir, ext) => readdirSync(dir, { recursive: true }).filter((f) => ext.some((e) => f.endsWith(e))).map((f) => join(dir, f));
const STR = String.raw`"((?:[^"\\]|\\.)*)"`;
// Launcher: tx("…") · Rust: t("…") / tf("…") · oyun içi mod: Tr.t("…") / Tr.f("…")
const AREAS = [
  { name: "launcher", src: files("src", [".ts", ".tsx"]), dict: "src/i18n", re: new RegExp(String.raw`\btx\(\s*` + STR, "g") },
  { name: "rust", src: files("src-tauri/src", [".rs"]), dict: "src-tauri/i18n", re: new RegExp(String.raw`i18n::tf?\(\s*` + STR, "g") },
  { name: "mod", src: files("companion/core/src/main/java", [".java"]), dict: "companion/core/src/main/resources/west_i18n", re: new RegExp(String.raw`\bTr\.[a-z]+\(\s*` + STR, "g") },
];

// Her dilde aynı kalanlar: marka ve format adları, klavye kısayolları, seçiciler
const SAME = new Set(["Banner", "Ashi", "AshiWest", "Modrinth", "Modrinth App", "CurseForge", "Prism Launcher", "MultiMC", "Minecraft Launcher", "Minecraft", ", Minecraft", "· Minecraft", "Minecraft {0}", "Beta", "Wiki", "Discord", "Vanilla", "Fabric", "Quilt", "Forge", "NeoForge", "Steve", "Offline", "Mica", "Acrylic", "West", "Client", "West Client", "West Client v", "West Companion", "West HUD", "X", "Y"]);
const same = (k) => SAME.has(k) || /^(Ctrl|Alt)\+/.test(k) || /textarea|\[title\]|xMidYMid|^ ?L\{0\}|sans-serif|\.mrpack$/.test(k);

let bad = 0;
for (const a of AREAS) {
  const keys = new Map();
  for (const f of a.src) for (const m of readFileSync(f, "utf8").matchAll(a.re)) keys.set(JSON.parse(`"${m[1].replace(/\\'/g, "'")}"`), f);
  for (const lang of ["en", "de"]) {
    const d = JSON.parse(readFileSync(join(a.dict, `${lang}.json`), "utf8"));
    const missing = [...keys].filter(([k]) => k && !(k in d) && !same(k));
    bad += missing.length;
    for (const [k, f] of missing) console.log(`[${a.name}/${lang}] ${f}: ${JSON.stringify(k)}`);
  }
  console.log(`${a.name}: ${keys.size} metin denetlendi`);
}
if (bad) {
  console.error(`${bad} eksik çeviri`);
  process.exit(1);
}
