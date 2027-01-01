import { Box3, BufferAttribute, BufferGeometry, DoubleSide, Group, Mesh, MeshLambertMaterial, Vector3, type Object3D } from "three";
import { MOBS, type Pack, type Part } from "./pack";

/**
 * Gerçek yaratıklar: oyundaki parça ölçüleri (mobs.json) ve oyuncunun kurulu oyunundaki dokular.
 * Ölçüler piksel, y aşağı bakar; oyun da çizerken modeli ters çevirir.
 */

const PI = Math.PI;
/** Oyunun çizerken uyguladığı ölçek */
const SCALE: Record<string, number> = { slime: 2, magma_cube: 2, wither: 2 };
const ARMS_OUT = /^(zombie|husk|drowned|giant|zombie_villager)$/, BOW = /^(skeleton|stray|bogged|parched)$/;
/** Yalnızca özel durumlarda görünen parçalar */
const HIDE = /chest|egg_belly|^arms$/;
const HELD: [RegExp, "i_bow" | "i_gold" | "i_stone" | "i_axe" | "i_crossbow"][] = [[BOW, "i_bow"], [/^zombified_piglin$|^piglin/, "i_gold"], [/^wither_skeleton$/, "i_stone"], [/^vindicator$/, "i_axe"], [/^pillager$/, "i_crossbow"]];

/** Oyunun kutu açılımı: üst şeritte alt ve üst yüz, altında dört yan */
function cubes(list: NonNullable<Part["c"]>, W: number, H: number) {
  const pos: number[] = [], nor: number[] = [], uv: number[] = [], idx: number[] = [];
  for (const c of list) {
    const [x, y, z, w, h, d, u, v, mirror = 0] = c as number[], g = c[9] ?? 0, [gx, gy, gz] = Array.isArray(g) ? g : [g, g, g];
    let x0 = x - gx, x1 = x + w + gx;
    const y0 = y - gy, y1 = y + h + gy, z0 = z - gz, z1 = z + d + gz;
    if (mirror) [x0, x1] = [x1, x0];
    const a = [x0, y0, z0], b = [x1, y0, z0], e = [x1, y1, z0], f = [x0, y1, z0], i = [x0, y0, z1], j = [x1, y0, z1], k = [x1, y1, z1], l = [x0, y1, z1], s = mirror ? -1 : 1;
    const face = (q: number[][], n: number[], u1: number, v1: number, u2: number, v2: number) => {
      const at = pos.length / 3;
      q.forEach((p) => { pos.push(...p); nor.push(...n); });
      uv.push(u2 / W, 1 - v1 / H, u1 / W, 1 - v1 / H, u1 / W, 1 - v2 / H, u2 / W, 1 - v2 / H);
      idx.push(at, at + 1, at + 2, at, at + 2, at + 3);
    };
    face([j, i, a, b], [0, -1, 0], u + d, v, u + d + w, v + d);
    face([e, f, l, k], [0, 1, 0], u + d + w, v + d, u + d + 2 * w, v);
    face([a, i, l, f], [-s, 0, 0], u, v + d, u + d, v + d + h);
    face([b, a, f, e], [0, 0, -1], u + d, v + d, u + d + w, v + d + h);
    face([j, b, e, k], [s, 0, 0], u + d + w, v + d, u + 2 * d + w, v + d + h);
    face([i, j, k, l], [0, 0, 1], u + 2 * d + w, v + d, u + 2 * d + 2 * w, v + d + h);
  }
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(new Float32Array(pos), 3));
  geo.setAttribute("normal", new BufferAttribute(new Float32Array(nor), 3));
  geo.setAttribute("uv", new BufferAttribute(new Float32Array(uv), 2));
  geo.setIndex(idx);
  return geo;
}

interface Joint { name: string; o: Object3D; r: [number, number, number]; y: number }

export class Creature {
  readonly root = new Group();
  readonly kind: string;
  /** Ekranda kapladığı boy (blok) */
  readonly tall: number;
  private readonly body = new Group();
  private readonly joints: Joint[] = [];
  private readonly mats: MeshLambertMaterial[] = [];

  /** fit: bu boydan büyükler küçültülür; item: eldeki eşyayı kuran işlev */
  constructor(pack: Pack, id: string, fit = 4, item?: (name: "i_bow" | "i_gold" | "i_stone" | "i_axe" | "i_crossbow") => Object3D | null) {
    const kind = this.kind = id.replace(/^.*:/, "");
    const layers = MOBS[kind] ?? MOBS.zombie;
    layers.forEach(([w, h, part], i) => {
      const map = pack.mob(kind, i), img = map.image as HTMLCanvasElement, k = img.width / w;
      const soft = kind === "slime" && i === 1 || kind === "sulfur_cube" && i === 0;
      const m = new MeshLambertMaterial({ map, alphaTest: soft ? 0.02 : 0.1, transparent: soft, side: DoubleSide });
      this.mats.push(m);
      this.body.add(this.part("root", part, m, w, img.height / k || h));
    });
    const s = SCALE[kind] ?? 1;
    this.body.scale.set(-s / 16, -s / 16, s / 16);
    this.body.position.y = 1.501 * s;
    // Modelin önü -z: sahnedeki herkes +z'ye bakar
    const turn = new Group();
    turn.rotation.y = PI;
    turn.add(this.body);
    const held = item && HELD.find(([r]) => r.test(kind)), arm = held && this.joints.find((j) => j.name === "right_arm");
    if (held && arm) {
      const it = item(held[1]);
      if (it) {
        const h = new Group();
        h.rotation.x = PI;
        h.position.set(-1, 9, -1);
        h.add(it);
        arm.o.add(h);
      }
    }
    this.root.add(turn);
    this.root.rotation.order = "YXZ";
    this.walk(0, 0);
    const b = new Box3().setFromObject(this.root), size = b.getSize(new Vector3()), big = Math.max(size.y, size.x * 0.7, size.z * 0.55), f = big > fit ? fit / big : 1;
    turn.scale.setScalar(f);
    // Uçanlar dışında ayaklar yerde
    if (b.min.y < -0.02) turn.position.y = -b.min.y * f;
    this.tall = (b.max.y - Math.min(0, b.min.y)) * f;
    this.root.traverse((o) => { if (o instanceof Mesh) o.castShadow = true; });
  }

  private part(name: string, p: Part, m: MeshLambertMaterial, w: number, h: number): Object3D {
    const o = new Group(), q = p.p ?? [0, 0, 0, 0, 0, 0];
    o.rotation.order = "ZYX";
    o.position.set(q[0], q[1], q[2]);
    o.rotation.set(q[3], q[4], q[5]);
    if (q.length > 6) o.scale.set(q[6], q[7], q[8]);
    if (p.c) o.add(new Mesh(cubes(p.c, w, h), m));
    for (const [n, c] of Object.entries(p.k ?? {})) {
      // Kolları hem bağlı hem serbest gelen köy yağmacıları: serbest olanlar kullanılır
      if (HIDE.test(n) && (n !== "arms" || p.k?.right_arm)) continue;
      if (this.kind === "armadillo" && n === "cube") continue;
      o.add(this.part(n, c, m, w, h));
    }
    this.joints.push({ name, o, r: [q[3], q[4], q[5]], y: q[1] });
    return o;
  }

  /** clock: saniye; go: 0 durur, 1 koşar */
  walk(clock: number, go: number) {
    const w = clock * 9, k = this.kind;
    for (const { name: n, o, r, y } of this.joints) {
      const left = n.startsWith("left"), side = left ? -1 : 1;
      if (/leg/.test(n)) {
        if (/spider/.test(k)) {
          const i = /middle_front/.test(n) ? 1 : /middle/.test(n) ? 2 : /front/.test(n) ? 3 : 0;
          o.rotation.y = r[1] + Math.cos(w * 1.3 + i * 1.6) * 0.4 * go * side;
          o.rotation.z = r[2] + Math.abs(Math.sin(w * 0.65 + i * 1.6)) * 0.35 * go * side;
        } else o.rotation.x = r[0] + Math.cos(w + ((left !== /front/.test(n)) ? PI : 0)) * (k === "enderman" ? 0.45 : 0.85) * go;
      } else if (/^(right|left)_arm$/.test(n)) {
        if (ARMS_OUT.test(k)) o.rotation.x = r[0] - PI / 2 + Math.sin(clock * 2 + side) * 0.06;
        else if (BOW.test(k)) { o.rotation.x = r[0] - PI / 2 + 0.05; o.rotation.y = r[1] + (left ? 0.5 : -0.1); }
        else if (/vindicator|piglin_brute|wither_skeleton/.test(k) && !left) o.rotation.x = r[0] - 1.7 + Math.sin(w * 0.5) * 0.35;
        else o.rotation.x = r[0] + Math.cos(w + (left ? 0 : PI)) * (k === "enderman" ? 0.35 : 0.7) * go;
      } else if (/wing/.test(n) && !/tip/.test(n)) o.rotation.z = r[2] + (k === "chicken" ? go * (0.5 + Math.sin(clock * 22) * 0.5) : Math.sin(clock * (/bee|vex|allay|bat/.test(k) ? 30 : 5)) * 0.5) * side;
      else if (/tentacle/.test(n)) o.rotation.x = r[0] + 0.25 + Math.sin(clock * 2.4 + o.position.x + o.position.z) * 0.2;
      else if (/^tail$|tail_(base|fin)/.test(n)) o.rotation.y = r[1] + Math.sin(clock * 5) * 0.3;
      else if (n === "head") { o.rotation.x = r[0] + Math.sin(clock * 1.3) * 0.05; o.rotation.y = r[1] + Math.sin(clock * 0.9) * 0.14 * (1 - go * 0.6); }
      else if (k === "blaze" && /^part/.test(n)) { const i = Number(n.slice(4)), R = [9, 7, 5][Math.floor(i / 4)], a = clock * (i < 8 ? 2 : -2) + (i * PI) / 2; o.position.set(Math.cos(a) * R, y + Math.cos(clock * 3 + i), Math.sin(a) * R); }
    }
    if (/slime|magma/.test(k)) { const q = Math.sin(w * 0.7) * 0.16 * Math.max(0.4, go); this.body.scale.y = (-SCALE[k] / 16) * (1 + q); this.body.scale.x = -(this.body.scale.z = (SCALE[k] / 16) * (1 - q * 0.6)); this.body.position.y = 1.501 * SCALE[k] * (1 + q); }
  }

  /** Vurulunca kızarır */
  hurt(v: number) { for (const m of this.mats) m.emissive.setRGB(v * 0.75, 0, 0); }
}
