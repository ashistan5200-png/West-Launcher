import { CanvasTexture, Color, DoubleSide, MeshBasicMaterial, MeshLambertMaterial, NearestFilter, NearestMipmapLinearFilter, RepeatWrapping, type Material, type Texture } from "three";
import { loadImage } from "skinview-utils";
import { api } from "@/lib/ipc";
import { hash } from "./voxel";
import MODELS from "./mobs.json";

/**
 * Minecraft dokuları. Launcher'la dağıtılmaz: oyuncunun bilgisayarında kurulu oyundan okunur. Oyun kurulu
 * değilse (ya da doku o sürümde yoksa) aynı yere düz renk konur, sahne yine çalışır.
 */

interface Tile {
  /** Sürümden sürüme değişen adlar */
  src: string[];
  /** Doku yoksa kullanılacak renk */
  flat: string;
  /** Oyunun biyoma göre boyadığı gri dokular */
  tint?: string;
  over?: { src: string[]; tint: string };
  /** Saydam pikselli (yaprak, çiçek, cam) */
  cut?: boolean;
  glow?: boolean;
}

const GRASS = "#86c65c", OAK = "#94e655", BIRCH = "#b4e07e";
const t = (src: string | string[], flat: string, more: Partial<Tile> = {}): Tile => ({ src: (Array.isArray(src) ? src : [src]).map((s) => (s.includes("/") ? s : `block/${s}`)), flat, ...more });

export const TILES = {
  grass_top: t("grass_block_top", "#58a86a", { tint: GRASS }),
  grass_side: t("grass_block_side", "#8f6350", { over: { src: ["block/grass_block_side_overlay"], tint: GRASS } }),
  dirt: t("dirt", "#8f6350"),
  path_top: t(["dirt_path_top", "grass_path_top"], "#d8b48a"),
  path_side: t(["dirt_path_side", "grass_path_side"], "#8f6350"),
  stone: t("stone", "#7d7d86"),
  cobble: t("cobblestone", "#74747c"),
  snow: t("snow", "#eef0ff"),
  oak_log: t("oak_log", "#6d5236"), oak_top: t("oak_log_top", "#a98a55"),
  birch_log: t("birch_log", "#d9d7cf"), birch_top: t("birch_log_top", "#c9b37c"),
  cherry_log: t(["cherry_log", "dark_oak_log"], "#3a2530"), cherry_top: t(["cherry_log_top", "dark_oak_log_top"], "#b57a78"),
  oak_leaves: t("oak_leaves", "#4a9a4a", { tint: OAK, cut: true }),
  birch_leaves: t("birch_leaves", "#6aa85a", { tint: BIRCH, cut: true }),
  cherry_leaves: t("cherry_leaves", "#eaa6c4", { cut: true }),
  planks: t("oak_planks", "#b58d57"), spruce: t("spruce_planks", "#70502f"),
  glass: t("glass", "#cfe6ee", { cut: true }),
  door_low: t("oak_door_bottom", "#8a6a3e", { cut: true }), door_top: t("oak_door_top", "#8a6a3e", { cut: true }),
  bricks: t("bricks", "#96604f"), stone_bricks: t("stone_bricks", "#78787f"),
  deepslate: t(["deepslate", "stone"], "#4f4f57"), deepslate_top: t(["deepslate_top", "stone"], "#56565e"), cobbled: t(["cobbled_deepslate", "cobblestone"], "#47474e"),
  tiles: t(["deepslate_tiles", "stone_bricks"], "#36363c"),
  ore_diamond: t(["deepslate_diamond_ore", "diamond_ore"], "#5ee2d6"), ore_gold: t(["deepslate_gold_ore", "gold_ore"], "#ffc552"),
  ore_iron: t(["deepslate_iron_ore", "iron_ore"], "#d8af93"), ore_redstone: t(["deepslate_redstone_ore", "redstone_ore"], "#e04a3a"), ore_lapis: t(["deepslate_lapis_ore", "lapis_ore"], "#3f6ad8"),
  wool: t(["white_wool", "wool_colored_white"], "#f0f0f0"),
  gold: t("gold_block", "#f5cf4a"), iron: t("iron_block", "#dcdcdc"), copper: t(["copper_block", "bricks"], "#c06b4f"),
  quartz: t("quartz_block_side", "#ece6de"),
  shroom: t(["shroomlight", "glowstone"], "#f2a04a", { glow: true }), lamp: t(["redstone_lamp_on", "redstone_lamp"], "#f5c98a", { glow: true }),
  hay: t("hay_block_side", "#c9a227"), hay_top: t("hay_block_top", "#c9a227"),
  lantern: t("lantern", "#ffcf7a", { cut: true }), torch: t(["torch", "torch_on"], "#ffd07a", { cut: true }),
  fire_log: t(["campfire_log_lit", "oak_log"], "#5a3a2e"), fire: t(["campfire_fire", "fire_0"], "#ff9a3c", { cut: true, glow: true }),
  tuft: t(["short_grass", "grass"], "#66b04e", { tint: GRASS, cut: true }),
  dandelion: t("dandelion", "#ffc552", { cut: true }), poppy: t("poppy", "#e0483a", { cut: true }), cornflower: t("cornflower", "#5a7ae0", { cut: true }), tulip: t("pink_tulip", "#eaa6c4", { cut: true }),
  table_top: t("crafting_table_top", "#a8713f"), table_side: t("crafting_table_side", "#8c5a30"), table_front: t("crafting_table_front", "#8c5a30"),
  i_sword: t("item/diamond_sword", "", { cut: true }), i_pick: t("item/diamond_pickaxe", "", { cut: true }), i_iron: t("item/iron_sword", "", { cut: true }),
  i_bow: t("item/bow", "", { cut: true }), i_gold: t(["item/golden_sword", "item/gold_sword"], "", { cut: true }), i_stone: t("item/stone_sword", "", { cut: true }),
  i_axe: t("item/iron_axe", "", { cut: true }), i_crossbow: t("item/crossbow_standby", "", { cut: true }),
  steve: t(["entity/player/wide/steve", "entity/steve"], ""),
} satisfies Record<string, Tile>;
export type TileName = keyof typeof TILES;

/** Blok → [üst, yan, alt] */
export const BLOCKS = {
  grass: ["grass_top", "grass_side", "dirt"], path: ["path_top", "path_side", "dirt"], oak: ["oak_top", "oak_log", "oak_top"], birch: ["birch_top", "birch_log", "birch_top"],
  cherry: ["cherry_top", "cherry_log", "cherry_top"], deep: ["deepslate_top", "deepslate", "deepslate_top"], hay: ["hay_top", "hay", "hay_top"],
} satisfies Record<string, [TileName, TileName, TileName]>;
export type BlockName = keyof typeof BLOCKS | TileName;
export const faceTile = (b: BlockName, ny: number): TileName => { const f = (BLOCKS as Record<string, TileName[]>)[b]; return f ? f[ny > 0 ? 0 : ny < 0 ? 2 : 1] : (b as TileName); };
export const isCut = (b: BlockName) => !!(TILES as Record<string, Tile>)[faceTile(b, 0)].cut;

/** Parça: duruş [x, y, z, dönüşler, ölçek], kutular [x, y, z, en, boy, derinlik, u, v, ayna, şişme], alt parçalar */
export interface Part { p?: number[]; c?: (number | number[])[][]; k?: Record<string, Part> }
export type Layer = [number, number, Part, string[][]];
export const MOBS = MODELS as unknown as Record<string, Layer[]>;
const TONE: Record<string, string> = { zombie: "#5a9a63", skeleton: "#cfd0dc", creeper: "#5fbf56", spider: "#43324a", enderman: "#241b36", slime: "#7fd070", villager: "#a8785c", cow: "#5a4030", pig: "#eda5a0", sheep: "#f0f0f0", chicken: "#f5f5f5" };

const canvas = (w: number, h: number) => {
  const cv = document.createElement("canvas");
  cv.width = w;
  cv.height = h;
  return cv;
};

/** Gri dokuyu biyom rengiyle çarpar; saydamlık korunur */
function tinted(img: CanvasImageSource & { width: number; height: number }, tint?: string) {
  const cv = canvas(img.width, img.height), g = cv.getContext("2d")!;
  g.drawImage(img, 0, 0);
  if (tint) {
    g.globalCompositeOperation = "multiply";
    g.fillStyle = tint;
    g.fillRect(0, 0, cv.width, cv.height);
    g.globalCompositeOperation = "destination-in";
    g.drawImage(img, 0, 0);
  }
  return cv;
}

function plain(c: string, w = 16, h = 16) {
  const cv = canvas(w, h), g = cv.getContext("2d")!, k = new Color();
  for (let x = 0; x < w; x++) for (let y = 0; y < h; y++) {
    g.fillStyle = `#${k.set(c).multiplyScalar(0.92 + hash(x, y, c.length) * 0.14).getHexString()}`;
    g.fillRect(x, y, 1, 1);
  }
  return cv;
}

export class Pack {
  private readonly art = new Map<string, HTMLCanvasElement>();
  private readonly tex = new Map<string, Texture>();
  private readonly mats = new Map<string, Material>();

  /** mobs: sahnede görünecek yaratıklar ("zombie") */
  static async load(mobs: string[]): Promise<Pack> {
    const p = new Pack(), jobs: { key: string; src: string[]; tint?: string; over?: boolean }[] = [];
    for (const [key, d] of Object.entries(TILES) as [string, Tile][]) {
      jobs.push({ key, src: d.src, tint: d.tint });
      if (d.over) jobs.push({ key, src: d.over.src, tint: d.over.tint, over: true });
    }
    for (const m of new Set(mobs)) (MOBS[m] ?? []).forEach((l, i) => l[3].forEach((src, j) => jobs.push({ key: `mob:${m}:${i}`, src: src.map((s) => `entity/${s}`), over: j > 0 })));
    const urls = await api.wrappedTextures(jobs.map((j) => j.src)).catch(() => []);
    const imgs = await Promise.all(jobs.map((_, i) => (urls[i] ? loadImage(urls[i]!).catch(() => null) : null)));
    jobs.forEach((j, i) => {
      const img = imgs[i], base = p.art.get(j.key);
      if (!img) return;
      const cv = tinted(img, j.tint);
      if (j.over && base) base.getContext("2d")!.drawImage(cv, 0, 0, base.width, base.height);
      else if (!j.over) p.art.set(j.key, cv);
    });
    return p;
  }

  has(key: string) { return this.art.has(key); }

  image(key: string): HTMLCanvasElement | undefined { return this.art.get(key); }

  texture(name: TileName): Texture {
    let x = this.tex.get(name);
    if (!x) {
      const d = TILES[name] as Tile;
      let cv = this.art.get(name) ?? plain(d.flat);
      // Hareketli dokularda (fener) ilk kare; ateşi kendi malzemesi oynatır
      if (cv.height > cv.width && name !== "fire") { const one = canvas(cv.width, cv.width); one.getContext("2d")!.drawImage(cv, 0, 0); cv = one; }
      x = new CanvasTexture(cv);
      x.magFilter = NearestFilter;
      // Saydam dokular uzakta erimesin
      x.minFilter = d.cut ? NearestFilter : NearestMipmapLinearFilter;
      x.anisotropy = 4;
      x.wrapS = x.wrapT = RepeatWrapping;
      this.tex.set(name, x);
    }
    return x;
  }

  /** shaded: köşe renkleri (gölgeli köşeler) kullanılsın */
  mat(name: TileName, shaded = true): Material {
    const key = `${name}${+shaded}`;
    let m = this.mats.get(key);
    if (!m) {
      const d = TILES[name] as Tile, o = { map: this.texture(name), vertexColors: shaded, alphaTest: d.cut ? 0.45 : 0, side: d.cut ? DoubleSide : undefined };
      if (o.side === undefined) delete o.side;
      m = d.glow ? new MeshBasicMaterial(o) : new MeshLambertMaterial(o);
      this.mats.set(key, m);
    }
    return m;
  }

  mob(kind: string, layer: number): Texture {
    const [w, h] = (MOBS[kind] ?? MOBS.zombie)[layer], tones = ["#8a6fae", "#b06a5a", "#6f9a7a", "#5a86b0"];
    const x = new CanvasTexture(this.art.get(`mob:${kind}:${layer}`) ?? plain(TONE[kind] ?? tones[Math.floor(hash(kind.length, kind.charCodeAt(0)) * 4)], w, h));
    x.magFilter = x.minFilter = NearestFilter;
    return x;
  }
}
