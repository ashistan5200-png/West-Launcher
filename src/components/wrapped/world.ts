import {
  AdditiveBlending, BoxGeometry, BufferAttribute, BufferGeometry, DoubleSide, CanvasTexture, Color, ColorManagement, DirectionalLight, Fog, Group, HemisphereLight, InstancedMesh, LinearSRGBColorSpace,
  Material, Mesh, MeshBasicMaterial, MeshLambertMaterial, Object3D, PCFSoftShadowMap, PerspectiveCamera, PointLight, Points, PointsMaterial, Scene, Sprite, SpriteMaterial, Texture, Vector3, WebGLRenderer,
} from "three";
import { PlayerObject } from "skinview3d";
import { loadImage, loadSkinToCanvas } from "skinview-utils";
import { LOOKS, rand, type Phase } from "@/components/Sky";
import type { Wrapped } from "@/lib/types";
import { locale } from "@/lib/i18n";
import { calendar, num, peakHour, persona } from "./facts";
import { Creature } from "./creature";
import type { BlockName, Pack, TileName } from "./pack";
import { backOut, blockMesh, bounceOut, build, clamp01, crossGeometry, digits, hash, label, mix, noise, pixelTexture, plainSkin, pxBox, smooth, texBox, type Block } from "./voxel";

/**
 * Yıl özetinin 3B dünyası. Bütün yıl tek bir patika: oyuncunun kendi karakteri bölümden bölüme koşar, kamera
 * peşinden gider, güneş yol boyunca batar. Her bölümün sayıları blok olarak kurulur. Gökyüzü arkadaki
 * CSS katmanıdır (WebGL açılmazsa hikâye yalnızca onunla sürer).
 */

type Mode = "charge" | "idle" | "run" | "wave" | "fall" | "cheer" | "fight" | "hero" | "sit" | "look";
const PI = Math.PI, GAP = 44, DEEP = -36;

interface Station {
  id: string;
  x: number;
  y: number;
  phase: Phase;
  cave: boolean;
  /** Karakterin durduğu yer ve baktığı yön */
  me: [number, number, number];
  face: number;
  cam: [number, number, number];
  look: [number, number, number];
  /** Sahnenin sağa kayması (pencere genişliğinin payı) */
  shift: number;
  /** Bölüm sürerken koşulan yol */
  run: number;
  mode: (t: number) => Mode;
  /** t: varıştan beri geçen süre; out: ayrılırken 0'dan 1'e */
  update: (t: number, out: number, dt: number) => void;
}

const LIGHT: Record<Phase | "cave", { key: string; k: number; sky: string; ground: string; h: number; lamp: number }> = {
  dawn: { key: "#ffc090", k: 1, sky: "#e2c6f2", ground: "#8a6298", h: 0.86, lamp: 0.35 },
  day: { key: "#fff0cc", k: 0.95, sky: "#d8ebff", ground: "#8a8ab0", h: 0.78, lamp: 0 },
  dusk: { key: "#ff9d62", k: 1.1, sky: "#c9a0e4", ground: "#6a4486", h: 0.82, lamp: 0.85 },
  night: { key: "#93a6ff", k: 0.62, sky: "#7f8ce4", ground: "#34347a", h: 0.8, lamp: 1 },
  cave: { key: "#8d7cff", k: 0.5, sky: "#c4c2ea", ground: "#5c5674", h: 0.9, lamp: 1 },
};

const glowTexture = () => {
  const cv = document.createElement("canvas");
  cv.width = cv.height = 64;
  const g = cv.getContext("2d")!, r = g.createRadialGradient(32, 32, 0, 32, 32, 32);
  r.addColorStop(0, "rgba(255,255,255,1)");
  r.addColorStop(0.3, "rgba(255,255,255,.35)");
  r.addColorStop(1, "rgba(255,255,255,0)");
  g.fillStyle = r;
  g.fillRect(0, 0, 64, 64);
  return new CanvasTexture(cv);
};

const PX = 1 / 16;

/** Oyuncu modeli: ayakları yerde, eklemleri yumuşak geçişle canlanan karakter */
class Walker {
  readonly root = new Group();
  readonly tag: Sprite | null;
  private readonly body = new PlayerObject();
  private readonly lift = new Group();
  private readonly held = new Group();
  /** Can: 0'dan büyükse kızarır */
  private red = 0;
  private stride = 0;
  private swing = 9;
  /** Etiketler üst üste binmesin diye ek yükseklik */
  lifted = 0;

  constructor(name: string) {
    this.lift.add(this.body);
    this.lift.scale.setScalar(PX);
    this.lift.position.y = 1;
    this.root.add(this.lift);
    this.body.skin.rightArm.add(this.held);
    this.held.position.set(-1, -9.5, 1);
    this.root.rotation.order = "YXZ";
    this.root.traverse((o) => { if (o instanceof Mesh) o.castShadow = true; });
    this.tag = name ? label(name, { height: 0.42, bg: "rgba(12,10,38,.72)" }) : null;
    if (this.tag) {
      this.tag.position.y = 2.55;
      this.tag.renderOrder = 5;
      this.root.add(this.tag);
    }
  }

  wear(cv: HTMLCanvasElement, slim: boolean) {
    this.body.skin.map = pixelTexture(cv);
    this.body.skin.modelType = slim ? "slim" : "default";
  }

  hold(item: Object3D | null) {
    this.held.clear();
    if (item) this.held.add(item);
  }

  hit() { this.swing = 0; }

  hurt(v: number) {
    if (v === this.red) return;
    this.red = v;
    this.body.traverse((o) => { for (const m of o instanceof Mesh ? [o.material].flat() : []) (m as MeshLambertMaterial).emissive?.setRGB(v * 0.75, 0, 0); });
  }

  pose(mode: Mode, clock: number, dt: number, speed = 1) {
    const s = this.body.skin, w = clock;
    this.stride += dt * 11 * speed;
    this.swing += dt;
    const a = Math.sin(this.stride);
    // [baş x, baş y, sağ kol x, z, sol kol x, z, sağ bacak, sol bacak, gövde y, zıplama, öne eğilme]
    let p: number[];
    switch (mode) {
      case "run": p = [-0.05, 0, a * 1.15, -0.08, -a * 1.15, 0.08, -a * 1.05, a * 1.05, a * 0.12, Math.abs(Math.cos(this.stride)) * 1.6, 0.14]; break;
      case "charge": p = [-0.05, 0, -1.5 + Math.sin(w * 7) * 0.3, -0.1, -a * 0.9, 0.08, -a * 0.95, a * 0.95, a * 0.1, Math.abs(Math.cos(this.stride)) * 1.2, 0.1]; break;
      case "fall": p = [0.35, 0, -2.7 + Math.sin(w * 13) * 0.25, -0.5, -2.7 - Math.sin(w * 13) * 0.25, 0.5, Math.sin(w * 9) * 0.45, -Math.sin(w * 9) * 0.45, 0, 0, 0]; break;
      case "wave": p = [-0.08, 0.1, -2.85, -0.35 + Math.sin(w * 8) * 0.28, 0.05, 0.1, 0, 0, 0, 0, 0]; break;
      case "cheer": { const j = Math.max(0, Math.sin(w * 6.5)); p = [-0.25, 0, -2.9, -0.35 + Math.sin(w * 13) * 0.12, -2.9, 0.35 - Math.sin(w * 13) * 0.12, j * 0.25, -j * 0.25, 0, j * 7, 0]; break; }
      case "fight": p = [0, 0, -0.75, -0.1, 0.25, 0.16, -0.28, 0.28, -0.12, Math.abs(Math.sin(w * 4)) * 0.6, 0.04]; break;
      case "hero": p = [0.02, -0.6 + Math.sin(w * 0.7) * 0.08, -0.42 + Math.sin(w * 1.6) * 0.05, -0.12, 0.35, 0.24, -0.24, 0.24, 0.12, 0, 0]; break;
      case "sit": p = [0.08 + Math.sin(w * 0.9) * 0.05, Math.sin(w * 0.6) * 0.3, -0.5, -0.05, -0.5, 0.05, -1.45, -1.45, 0, -9.5, 0]; break;
      case "look": p = [-0.42 + Math.sin(w * 0.8) * 0.05, Math.sin(w * 0.5) * 0.12, 0.05, -0.08, 0.05, 0.08, 0, 0, 0, 0, 0]; break;
      default: p = [Math.sin(w * 0.9) * 0.05, Math.sin(w * 0.55) * 0.22, Math.sin(w * 1.5) * 0.05, -0.07 - Math.sin(w * 1.5) * 0.03, -Math.sin(w * 1.5) * 0.05, 0.07 + Math.sin(w * 1.5) * 0.03, 0, 0, 0, 0, 0];
    }
    if (this.swing < 0.34) {
      const k = this.swing / 0.34;
      p[2] = mix(-2.7, 0.15, smooth(k * 1.3));
      p[8] = mix(0.5, -0.4, k);
    }
    const f = 1 - Math.exp(-dt * (mode === "run" || this.swing < 0.34 ? 30 : 11));
    const to = (o: { x: number; y: number; z: number }, x: number, y: number, z: number) => { o.x += (x - o.x) * f; o.y += (y - o.y) * f; o.z += (z - o.z) * f; };
    to(s.head.rotation, p[0], p[1], 0);
    to(s.rightArm.rotation, p[2], 0, p[3]);
    to(s.leftArm.rotation, p[4], 0, p[5]);
    to(s.rightLeg.rotation, p[6], 0, mode === "sit" ? -0.12 : 0);
    to(s.leftLeg.rotation, p[7], 0, mode === "sit" ? 0.12 : 0);
    s.body.rotation.y += (p[8] - s.body.rotation.y) * f;
    this.lift.position.y += (1 + p[9] * PX - this.lift.position.y) * f;
    if (this.tag) this.tag.position.y += ((mode === "sit" ? 1.95 + this.lifted : 2.55) - this.tag.position.y) * f;
    this.lift.rotation.x += (p[10] - this.lift.rotation.x) * f;
  }
}

/** Ölçeklenen küplerde doku gerilmez, tekrarlanır */
function stretch<T extends Material>(m: T): T {
  m.onBeforeCompile = (s) => {
    s.vertexShader = s.vertexShader.replace("#include <uv_vertex>", `#include <uv_vertex>
      #ifdef USE_INSTANCING
        vec3 sc = vec3(length(instanceMatrix[0].xyz), length(instanceMatrix[1].xyz), length(instanceMatrix[2].xyz));
        vMapUv *= abs(normal.y) > 0.5 ? sc.xz : vec2(abs(normal.x) > 0.5 ? sc.z : sc.x, sc.y);
      #endif`);
  };
  return m;
}

const box = (w: number, h: number, d: number, m: Material, x = 0, y = 0, z = 0) => {
  const b = new Mesh(new BoxGeometry(w, h, d), m);
  b.position.set(x, y, z);
  b.castShadow = true;
  return b;
};
const lit = (c: string) => new MeshBasicMaterial({ color: c });

/** Elde tutulan eşya: oyunun 16x16 simgesi, oyundaki gibi bir piksel kalınlığında */
function item(pack: Pack, name: TileName, size = 0.85) {
  const g = new Group(), img = pack.image(name);
  if (!img) return g;
  const n = img.width, px = img.getContext("2d")!.getImageData(0, 0, n, n).data, on = (x: number, y: number) => x >= 0 && y >= 0 && x < n && y < n && px[(y * n + x) * 4 + 3] > 100;
  const pos: number[] = [], col: number[] = [], nor: number[] = [], c = new Color();
  const faces: [number[], number[][]][] = [
    [[0, 0, 1], [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]]], [[0, 0, -1], [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]]],
    [[1, 0, 0], [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]]], [[-1, 0, 0], [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]]],
    [[0, 1, 0], [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]]], [[0, -1, 0], [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]]],
  ];
  for (let y = 0; y < n; y++) for (let x = 0; x < n; x++) {
    if (!on(x, y)) continue;
    const i = (y * n + x) * 4;
    c.setRGB(px[i] / 255, px[i + 1] / 255, px[i + 2] / 255);
    for (const [d, q] of faces) {
      if (!d[2] && on(x + d[0], y - d[1])) continue;
      for (const k of [0, 1, 2, 0, 2, 3]) { pos.push(x + q[k][0], n - 1 - y + q[k][1], q[k][2]); nor.push(...d); col.push(c.r, c.g, c.b); }
    }
  }
  const geo = new BufferGeometry();
  geo.setAttribute("position", new BufferAttribute(new Float32Array(pos), 3));
  geo.setAttribute("normal", new BufferAttribute(new Float32Array(nor), 3));
  geo.setAttribute("color", new BufferAttribute(new Float32Array(col), 3));
  const m = new Mesh(geo, new MeshLambertMaterial({ vertexColors: true })), tilt = new Group();
  m.castShadow = true;
  // Sap avuca gelsin, uç ileri baksın
  m.scale.setScalar((size * 16) / n);
  m.position.set(-2.6 * size, -2.6 * size, -0.5);
  const spin = new Group();
  spin.add(m);
  spin.rotation.z = -PI / 4;
  tilt.add(spin);
  tilt.rotation.y = -PI / 2;
  g.add(tilt);
  return g;
}

/** Eldeki fener ve çalışma masası: küçük bloklar */
function inHand(o: Object3D, size: number, y: number) {
  const g = new Group();
  o.scale.setScalar(size);
  o.position.set(0, y, 1.5);
  g.add(o);
  return g;
}

function lantern(pack: Pack) {
  const g = new Group(), a = pxBox(pack, "lantern", [6, 7, 6], [0, 2, 6, 7], [0, 9, 6, 6]), b = pxBox(pack, "lantern", [4, 2, 4], [1, 0, 4, 2], [1, 10, 4, 4]);
  a.position.y = 3.5 / 16;
  b.position.y = 8 / 16;
  for (const m of [a, b]) m.material = (m.material as MeshLambertMaterial).clone();
  for (const m of [a, b]) (m.material as MeshLambertMaterial).emissive.set("#a8763a");
  g.add(a, b);
  return g;
}

/** Zindanda ya da arenada karşısına çıkan: yaratık ya da oyuncu */
interface Foe { root: Group; step: (clock: number, dt: number, go: number) => void; hurt: (v: number) => void; tall: number; tag?: Sprite | null }

export interface WorldConfig {
  data: Wrapped;
  player: string;
  skin: { dataUrl: string; slim: boolean };
  scenes: { id: string; phase: Phase; cave?: boolean }[];
  /** En çok oynanan paketlerin simgeleri (yoksa null) */
  icons: (string | null)[];
  still: boolean;
  /** Performans modu: düşük çözünürlük ve gölgesiz başlar */
  light: boolean;
  pack: Pack;
}

export class World {
  private readonly gl: WebGLRenderer;
  private readonly scene = new Scene();
  private readonly cam = new PerspectiveCamera(40, 1, 0.1, 160);
  private readonly key = new DirectionalLight();
  private readonly hemi = new HemisphereLight();
  private readonly lamps = [new PointLight("#ffb060", 0, 16, 1.6), new PointLight("#ff8a4c", 0, 16, 1.6)];
  private readonly fog = new Fog("#000", 34, 84);
  private readonly me: Walker;
  private readonly stations: Station[];
  private readonly glow = glowTexture();
  private readonly halo = new SpriteMaterial({ map: this.glow, color: "#ffb867", transparent: true, opacity: 0, blending: AdditiveBlending, depthWrite: false, fog: false });
  private readonly bulb = new MeshBasicMaterial({ color: "#ffd9a0" });
  private readonly clouds = new Group();
  private readonly flies: Points;
  private readonly bits: InstancedMesh;
  private readonly live: { p: Vector3; v: Vector3; life: number; max: number; s: number; g: number; floor: number }[] = [];
  private next = 0;
  private readonly tmp = new Object3D();
  private readonly pack: Pack;
  /** Adıyla anılan herkes: kendi skini gelince giyer */
  private readonly people = new Map<string, Walker[]>();
  private readonly herd: { c: Creature; x: number; z: number; r: number; seed: number }[] = [];
  private readonly fire: { m: Mesh; frames: number }[] = [];

  private at = -1;
  private since = 0;
  private trip: { from: Vector3; base: Vector3; cave: boolean; at: number; t: number; dur: number } | null = null;
  private readonly base = new Vector3();
  private readonly eye = new Vector3();
  private readonly aim = new Vector3();
  private shift = 0.2;
  private readonly sun: [number, number] = [50, 50];
  private readonly mouse = { x: 0, y: 0, sx: 0, sy: 0 };
  private readonly watch: ResizeObserver;
  private raf = 0;
  private prev = 0;
  private clock = 0;
  private slow = 0;
  private quality = 2;
  private dead = false;

  constructor(private readonly host: HTMLElement, private readonly cfg: WorldConfig, private readonly onFail: () => void) {
    this.pack = cfg.pack;
    if (cfg.light) this.quality = 1;
    // skinview3d renk yönetimini kapatır; hangisi önce açılırsa açılsın renkler aynı kalsın
    ColorManagement.enabled = false;
    this.gl = new WebGLRenderer({ alpha: true, antialias: true, powerPreference: "high-performance" });
    this.gl.outputColorSpace = LinearSRGBColorSpace;
    this.gl.shadowMap.enabled = true;
    this.gl.shadowMap.type = PCFSoftShadowMap;
    this.gl.setClearColor(0, 0);
    this.gl.domElement.className = "wr-3d";
    this.gl.domElement.addEventListener("webglcontextlost", this.fail);
    host.appendChild(this.gl.domElement);

    this.key.castShadow = !cfg.light;
    this.key.shadow.mapSize.set(2048, 2048);
    this.key.shadow.bias = -0.0006;
    this.key.shadow.normalBias = 0.03;
    Object.assign(this.key.shadow.camera, { left: -17, right: 17, top: 17, bottom: -17, near: 1, far: 70 });
    this.scene.fog = this.fog;
    this.scene.add(this.key, this.key.target, this.hemi, ...this.lamps, this.clouds);

    this.me = new Walker(cfg.player);
    this.scene.add(this.me.root);

    let x = 0;
    this.stations = cfg.scenes.map((s) => {
      const st: Station = {
        id: s.id, x, y: s.cave ? DEEP : 0, phase: s.phase, cave: !!s.cave, me: [0, 0, 0], face: -0.35, cam: [0, 4.6, 15], look: [0, 2.2, 0], shift: 0.2, run: s.id === "distance" ? 34 : 0, mode: () => "idle", update: () => {},
      };
      x += GAP + st.run;
      return st;
    });
    this.terrain(x - GAP);
    this.props(x - GAP);
    this.stations.forEach((s) => this.furnish(s));
    this.animals();

    this.bits = new InstancedMesh(new BoxGeometry(1, 1, 1), new MeshLambertMaterial(), 420);
    this.bits.frustumCulled = false;
    for (let i = 0; i < 420; i++) {
      this.live.push({ p: new Vector3(), v: new Vector3(), life: 0, max: 1, s: 0, g: 0, floor: 0 });
      this.bits.setColorAt(i, new Color("#fff"));
    }
    this.flies = this.fireflies();
    this.scene.add(this.bits, this.flies);

    void loadImage(cfg.skin.dataUrl).then((img) => {
      if (this.dead) return;
      const cv = document.createElement("canvas");
      loadSkinToCanvas(cv, img);
      this.me.wear(cv, cfg.skin.slim);
      if (cfg.still) this.frame(0);
    }).catch(() => {});

    this.watch = new ResizeObserver(() => this.resize());
    this.watch.observe(host);
    this.resize();
    window.addEventListener("pointermove", this.move);
    if (!cfg.still) this.raf = requestAnimationFrame(this.loop);
  }

  // ───────── Dünya ─────────

  private hole(x: number, z: number) {
    return this.stations.some((s) => s.cave && Math.abs(x - s.x) <= 1 && Math.abs(z) <= 1);
  }

  /** Zeminin yüksekliği: patika ve bölüm meydanları düz, arkası tepe */
  private height = (x: number, z: number): number => {
    if (z > -4 && z < 9) return z > 6 ? -Math.round((z - 6) * 0.5 * noise(x * 0.12, z * 0.2) * 1.4) : 0;
    if (z >= 9) return -1 - Math.round(noise(x * 0.12, z * 0.2) * 2);
    let near = 99;
    for (const s of this.stations) near = Math.min(near, Math.abs(x - s.x));
    const open = 1 - smooth((near - 14) / 7);
    const back = clamp01((-z - mix(6, 14, open)) / 18);
    const n = noise(x * 0.07 + 9, z * 0.09) * 0.7 + noise(x * 0.19, z * 0.21) * 0.3;
    return Math.floor(back * (0.6 + n * 7.4));
  };

  private terrain(end: number) {
    const memo = new Map<number, number>();
    const h = (x: number, z: number) => {
      const k = (x + 200) * 256 + z + 100;
      let v = memo.get(k);
      if (v === undefined) memo.set(k, v = this.hole(x, z) ? -99 : this.height(x, z));
      return v;
    };
    const solid = (x: number, y: number, z: number) => y < h(x, z);
    for (let cx = -48; cx < end + 48; cx += 32) {
      const blocks: Block[] = [];
      for (let x = cx; x < cx + 32; x++) for (let z = -38; z < 15; z++) {
        const top = h(x, z);
        if (top < -50) continue;
        const low = Math.max(-7, Math.min(top - 1, h(x - 1, z), h(x + 1, z), h(x, z + 1)));
        const r = hash(x, 3, z), path = Math.abs(z + Math.round(Math.sin(x * 0.17) * 0.6)) <= 1;
        const cap: BlockName = path ? "path" : top > 5 + r * 1.4 ? "snow" : top > 4 + r ? "stone" : "grass";
        for (let y = top - 1; y >= low; y--) blocks.push({ x, y, z, b: y === top - 1 ? cap : cap !== "stone" && y > top - 4 ? "dirt" : "stone" });
      }
      this.scene.add(blockMesh(this.pack, blocks, solid));
    }
  }

  private props(end: number) {
    // Oyundaki ağaçlar: meşe, huş, kiraz
    const tree = (seed: number, kind: "oak" | "birch" | "cherry") => {
      const r = rand(seed), blocks: Block[] = [], leaf = `${kind}_leaves` as BlockName, tall = kind === "oak" ? 4 + Math.floor(r() * 3) : kind === "birch" ? 5 + Math.floor(r() * 2) : 6;
      const add = (x: number, y: number, z: number) => { if (x || z || y >= tall) blocks.push({ x, y, z, b: leaf }); };
      for (let y = 0; y < tall; y++) blocks.push({ x: 0, y, z: 0, b: kind });
      if (kind === "cherry") {
        for (const [x, y] of [[1, 3], [2, 4], [-1, 4], [-2, 5]]) blocks.push({ x, y, z: 0, b: kind });
        for (let x = -4; x <= 4; x++) for (let z = -3; z <= 3; z++) for (let y = 4; y <= 8; y++) if (Math.hypot(x / 1.25, (y - 5.6) * 1.35, z) + hash(x + seed, y, z) * 0.8 < 3.4 && !(blocks.some((b) => b.x === x && b.y === y && b.z === z))) add(x, y, z);
      } else {
        for (let y = tall - 3; y <= tall; y++) {
          const R = y < tall - 1 ? 2 : 1;
          for (let x = -R; x <= R; x++) for (let z = -R; z <= R; z++) if (Math.abs(x) < R || Math.abs(z) < R || (y < tall && hash(x + seed, y, z) > 0.45)) add(x, y, z);
        }
      }
      return build(this.pack, blocks);
    };
    const kinds = [tree(3, "oak"), tree(8, "oak"), tree(21, "oak"), tree(5, "birch"), tree(12, "birch"), tree(15, "cherry"), tree(31, "cherry")];
    const r = rand(90210);
    const free = (x: number, z: number) => this.stations.every((s) => Math.abs(x - s.x - s.run / 2) > (z > -14 ? 14 + s.run / 2 : 0));
    for (let x = -44; x < end + 44; x += 3.4) {
      const z = -6 - r() * 24, xx = Math.round(x + r() * 2);
      if (!free(xx, z) || (z > -7 && r() < 0.5)) continue;
      const k = Math.floor(r() * kinds.length), m = kinds[k].clone(), zz = Math.round(z);
      m.position.set(xx, this.height(xx, zz), zz);
      this.scene.add(m);
    }
    // çimen ve çiçekler: her tür tek çizimde
    const plants: [TileName, number][] = [["tuft", 620], ["dandelion", 60], ["poppy", 60], ["cornflower", 50], ["tulip", 50]], cross = crossGeometry();
    for (const [tile, n] of plants) {
      // Dokusuz çiçek düz bir levha olurdu
      if (!this.pack.has(tile)) continue;
      const m = new InstancedMesh(cross, this.pack.mat(tile, false), n);
      for (let i = 0; i < n; i++) {
        const x = Math.floor(-44 + r() * (end + 88)), z = Math.floor(r() < 0.6 ? -3 - r() * 9 : 3 + r() * 5), gone = this.hole(x, z) || Math.abs(z + Math.round(Math.sin(x * 0.17) * 0.6)) <= 1;
        this.tmp.position.set(x + 0.5 + (r() - 0.5) * 0.3, gone ? -9 : this.height(x, z), z + 0.5 + (r() - 0.5) * 0.3);
        this.tmp.rotation.set(0, 0, 0);
        this.tmp.scale.setScalar(tile === "tuft" ? 0.8 + r() * 0.2 : 0.9);
        this.tmp.updateMatrix();
        m.setMatrixAt(i, this.tmp.matrix);
      }
      m.frustumCulled = false;
      m.receiveShadow = true;
      this.scene.add(m);
    }
    // yol fenerleri: akşam yanar
    for (let x = -31; x < end + 40; x += 11) {
      if (this.stations.some((s) => s.x === x || (Math.abs(x - s.x) < 9 && !s.run))) continue;
      const g = new Group(), h = new Sprite(this.halo), l = lantern(this.pack);
      l.position.y = 2.25;
      h.position.y = 2.5;
      h.scale.setScalar(4);
      g.add(texBox(this.pack, "planks", 0.25, 2.25, 0.25, 0, 1.125, 0), l, h);
      g.position.set(x + 0.5, 0, -2.5);
      this.scene.add(g);
    }
    const fluff = new MeshLambertMaterial({ color: "#fff", transparent: true, opacity: 0.86, emissive: "#fff", emissiveIntensity: 0.18, fog: false });
    for (let i = 0; i < 9; i++) {
      const g = new Group();
      for (let j = 0; j < 3 + r() * 3; j++) g.add(new Mesh(new BoxGeometry(2 + r() * 2.6, 0.8, 1.4 + r() * 1.4), fluff));
      g.children.forEach((c, j) => c.position.set(j * 1.7 - 3, (j % 2) * 0.7 + r() * 0.3, r() * 1.5));
      g.position.set(-45 + i * 11, 12 + r() * 9, -30 - r() * 8);
      this.clouds.add(g);
    }
  }

  private fireflies() {
    const g = new BufferGeometry(), r = rand(5), p = new Float32Array(70 * 3);
    for (let i = 0; i < 70; i++) p.set([(r() - 0.5) * 30, 0.5 + r() * 5, -9 + r() * 13], i * 3);
    g.setAttribute("position", new BufferAttribute(p, 3));
    const m = new Points(g, new PointsMaterial({ map: this.glow, color: "#ffd58a", size: 0.42, transparent: true, opacity: 0, blending: AdditiveBlending, depthWrite: false, fog: false }));
    m.frustumCulled = false;
    m.userData.home = p.slice();
    return m;
  }

  /** Yol kenarında otlayan hayvanlar */
  private animals() {
    const kinds = ["cow", "sheep", "pig", "chicken", "sheep", "cow"], r = rand(77);
    this.stations.forEach((s, i) => {
      if (s.id === "fight" || s.id === "intro") return;
      for (const side of [-1, 1]) {
        const c = new Creature(this.pack, kinds[(i * 2 + (side > 0 ? 1 : 0)) % kinds.length]), x = s.x + s.run / 2 + side * (GAP / 2 - 5 + s.run / 2 - r() * 3);
        this.scene.add(c.root);
        this.herd.push({ c, x, z: -4.5 - r() * 2.5, r: 1.6 + r(), seed: r() * 20 });
      }
    });
  }

  private graze() {
    for (const { c, x, z, r, seed } of this.herd) {
      if (!(c.root.visible = Math.abs(x - this.base.x) < 40 && this.base.y > -8)) continue;
      // Yarım turda bir durup otlar
      const t = this.clock * 0.22 + seed, n = Math.floor(t), k = t - n, a = (n + smooth(k / 0.6)) * 2.1, go = k < 0.6 ? Math.sin((k / 0.6) * PI) : 0;
      const px = x + Math.sin(a) * r, pz = z + Math.cos(a) * r * 0.6;
      c.root.position.set(px, this.height(Math.floor(px), Math.floor(pz)), pz);
      c.root.rotation.y = a + PI / 2;
      c.walk(this.clock + seed, go * 0.8);
    }
  }

  private person(name: string) {
    const w = new Walker(name), steve = this.pack.image("steve");
    w.wear(steve && steve.height === steve.width ? steve : plainSkin(name || "x"), false);
    if (name) this.people.set(name, [...(this.people.get(name) ?? []), w]);
    return w;
  }

  /** Skini sonradan gelen oyuncu kendi görünüşünü alır */
  face(name: string, dataUrl: string, slim: boolean) {
    const list = this.people.get(name);
    if (list) void loadImage(dataUrl).then((img) => {
      if (this.dead) return;
      const cv = document.createElement("canvas");
      loadSkinToCanvas(cv, img);
      list.forEach((w) => w.wear(cv, slim));
      this.once();
    }).catch(() => {});
  }

  private torch(root: Group, x: number, y: number, z: number) {
    const m = pxBox(this.pack, "torch", [2, 10, 2], [7, 6, 2, 10], [7, 6, 2, 2]), h = new Sprite(this.halo);
    m.material = new MeshBasicMaterial({ map: this.pack.texture("torch") });
    m.position.set(x, y + 0.31, z);
    h.position.set(x, y + 0.6, z + 0.2);
    h.scale.setScalar(5);
    root.add(m, h);
  }

  /** Dövüş: rakipler sırayla koşar, ilk darbede savrulur, ikincisinde devrilir */
  private arena(s: Station, root: Group, foes: Foe[], tones: string[]) {
    const beat = 2.3, H1 = 1.25, H2 = 2.1, END = 2.85, done = foes.map(() => [-1, -1]);
    foes.forEach((f) => root.add(f.root));
    return (t: number, _out: number, dt: number) => {
      if (t < 0.4) done.forEach((d) => d.fill(-1));
      foes.forEach((f, i) => {
        const cycle = Math.max(2, foes.length) * beat, u = this.cfg.still ? (i ? -1 : 1.1) : t - 0.35 - i * beat, n = Math.floor(u / cycle), k = u - n * cycle;
        f.root.visible = u > 0 && k < END;
        if (!f.root.visible) return;
        const X = s.me[0] + 1.75, z = s.me[2] - 0.1, back = clamp01((k - H1) / (H2 - H1)), fall = clamp01((k - H2) / 0.4), gone = clamp01((k - H2 - 0.5) / 0.22);
        const x = k < H1 ? mix(X + 10, X, smooth(k / H1)) : k < H2 ? X + Math.sin(back * PI) * 1.9 : X + smooth(fall) * 1.1;
        f.root.position.set(x, k > H1 && k < H2 ? Math.sin(Math.min(1, back * 2) * PI) * 0.45 : 0, z + Math.sin(i * 2.1) * 2.4 * (1 - clamp01(k / H1)));
        f.root.rotation.set(0, -PI / 2, -fall * (PI / 2));
        f.root.scale.setScalar(1 - gone);
        if (f.tag) f.tag.visible = k < H2;
        f.hurt(k >= H1 && k < H1 + 0.35 || k >= H2 ? 1 : 0);
        f.step(this.clock + i * 3, dt, k < H2 ? 1 : 0);
        for (const [j, at] of [H1, H2].entries()) if (k > at - 0.1 && k < at + 0.5 && done[i][j] !== n) {
          done[i][j] = n;
          this.me.hit();
          this.burst(s.x + X - 0.2, s.y + Math.min(1.6, f.tall * 0.6), z + 0.3, j ? 20 : 10, tones, { up: 3.6, wide: 2.8, floor: s.y + 0.05, size: 0.12 });
        }
        if (gone > 0 && gone < 0.5) this.burst(s.x + X + 1.6, s.y + 0.5, z, 2, ["#fff", "#e6e6ee"], { up: 1.8, wide: 1.4, g: -1, life: 0.7, size: 0.24, floor: s.y });
      });
    };
  }

  /** Blok kırıntısı, toz, konfeti */
  private burst(x: number, y: number, z: number, n: number, tones: string[], o: { up?: number; wide?: number; size?: number; life?: number; g?: number; floor?: number } = {}) {
    if (this.cfg.still) return;
    for (let i = 0; i < n; i++) {
      const b = this.live[this.next], a = Math.random() * PI * 2, w = (o.wide ?? 2.4) * Math.random();
      b.p.set(x, y, z);
      b.v.set(Math.cos(a) * w, (o.up ?? 4) * (0.5 + Math.random() * 0.7), Math.sin(a) * w);
      b.max = b.life = (o.life ?? 0.9) * (0.7 + Math.random() * 0.6);
      b.s = (o.size ?? 0.16) * (0.6 + Math.random() * 0.8);
      b.g = o.g ?? 12;
      b.floor = o.floor ?? y - 0.2;
      this.bits.setColorAt(this.next, new Color(tones[Math.floor(Math.random() * tones.length)]));
      this.next = (this.next + 1) % this.live.length;
    }
    if (this.bits.instanceColor) this.bits.instanceColor.needsUpdate = true;
  }

  // ───────── Bölümler ─────────

  private furnish(s: Station) {
    const { data: w } = this.cfg, root = new Group();
    root.position.set(s.x, s.y, 0);
    this.scene.add(root);
    /** Zaman içinde bir kez olacak işler; bölüme her girişte baştan */
    const cues = (list: [number, () => void][]) => { let last = 0; return (t: number) => { for (const [at, f] of list) if (at > last && at <= t) f(); last = t; }; };

    if (s.id === "intro") {
      // Yılın rakamları gökten blok blok iner
      const cells = digits(w.year), size = 0.56;
      const m = new InstancedMesh(new BoxGeometry(size, size, size), new MeshLambertMaterial({ map: this.pack.texture("wool") }), cells.length);
      m.castShadow = m.receiveShadow = true;
      m.frustumCulled = false;
      const warm = ["#ff8a4c", "#ff9d62", "#ff7a3a", "#ffb070"], pale = ["#fff3df", "#ffe6c8", "#fffaf0"];
      cells.forEach((c, i) => m.setColorAt(i, new Color(c.d >= 2 ? warm[Math.floor(hash(c.x * 2, c.y) * 4)] : pale[Math.floor(hash(c.x * 2, c.y) * 3)])));
      root.add(m);
      s.me = [0.5, 0, 1.2];
      s.cam = [-1.5, 2.6, 19.5];
      s.look = [0, 3.3, 0];
      s.shift = 0.245;
      const lands = cells.map((c) => 0.5 + c.d * 0.28 + c.y * 0.09 + hash(c.x * 2, c.y, 4) * 0.16);
      const cue = cues([0, 1, 2, 3].map((d) => [1.15 + d * 0.28, () => this.burst(s.x + (d - 1.5) * 3.7, 0.1, -3.6, 16, ["#d8b48a", "#cda67c", "#ffe0b8"], { wide: 3.4, up: 2.2, g: 7 })]));
      s.update = (t, out) => {
        cue(t);
        cells.forEach((c, i) => {
          const k = clamp01((t - lands[i]) / 0.75), y = 0.35 + c.y * size;
          this.tmp.position.set(c.x * size, y + (1 - bounceOut(k)) * 15 + out * out * (6 + c.y), -4);
          this.tmp.rotation.set((1 - k) * 2.4 * (hash(i, 1) - 0.5), (1 - k) * 3 * (hash(i, 2) - 0.5), 0);
          this.tmp.scale.setScalar(k > 0 ? Math.max(0.001, 1 - out) : 0.001);
          this.tmp.updateMatrix();
          m.setMatrixAt(i, this.tmp.matrix);
        });
        m.instanceMatrix.needsUpdate = true;
      };
      s.mode = (t) => (t < 2.8 ? "look" : t < 5.4 ? "wave" : "idle");
    } else if (s.id === "total") {
      // Bütün yıl bir halka: her blok bir gün, yüksekliği o gün oynanan süre
      const c = calendar(w), days = c.weeks.flatMap((wk, i) => wk.map((d, j) => ({ d, i, j }))).filter((x) => x.d);
      const n = c.weeks.length, m = new InstancedMesh(new BoxGeometry(1, 1, 1), stretch(new MeshLambertMaterial({ map: this.pack.texture("wool") })), days.length);
      m.castShadow = m.receiveShadow = true;
      m.frustumCulled = false;
      const lo = new Color("#6d5bd0"), mid = new Color("#ff8a4c"), hi = new Color("#ffe6a8"), none = new Color("#e9f4fa");
      const v = days.map(({ d }) => (d!.secs > 0 ? Math.sqrt(d!.secs / c.max) : 0));
      days.forEach((_, i) => m.setColorAt(i, v[i] ? (v[i] < 0.6 ? lo.clone().lerp(mid, v[i] / 0.6) : mid.clone().lerp(hi, (v[i] - 0.6) / 0.4)) : none));
      const ring = new Group();
      ring.add(m);
      for (let k = 0; k < 12; k++) {
        const a = ((k + 0.5) / 12) * PI * 2, l = label(new Date(w.year, k, 1).toLocaleDateString(locale(), { month: "short" }), { height: 0.62 });
        l.position.set(Math.sin(a) * 8.6, 0.6, Math.cos(a) * 8.6);
        ring.add(l);
      }
      const beam = new Mesh(new BoxGeometry(0.34, 26, 0.34), new MeshBasicMaterial({ color: "#ffe6a8", transparent: true, opacity: 0, blending: AdditiveBlending, depthWrite: false, fog: false }));
      const best = days.findIndex(({ d }) => d!.date.getTime() === c.best?.date.getTime());
      ring.add(beam);
      root.add(ring);
      const place = (i: number) => { const { i: wk, j } = days[i], a = ((wk + 0.5) / n) * PI * 2, r = 4 + j * 0.56; return [Math.sin(a) * r, Math.cos(a) * r, a, r]; };
      if (best >= 0) { const [x, z] = place(best); beam.position.set(x, 13 + v[best] * 3.7, z); }
      s.cam = [0, 11.5, 21.5];
      s.look = [0, 1.7, 0];
      s.shift = 0.2;
      s.update = (t, out) => {
        ring.rotation.y = 0.35 - t * 0.055;
        days.forEach((x, i) => {
          const [px, pz, a, r] = place(i), k = backOut((t - 0.25 - (x.i / n) * 1.9 - x.j * 0.03) / 0.7) * (1 - smooth(out * 2)), h = Math.max(0.08, 0.1 + v[i] * 3.6 * Math.max(0, k)) * (t < 0.2 ? 0.8 : 1);
          this.tmp.position.set(px, h / 2, pz);
          this.tmp.rotation.set(0, a, 0);
          this.tmp.scale.set((r * PI * 2) / n - 0.07, h, 0.48);
          this.tmp.updateMatrix();
          m.setMatrixAt(i, this.tmp.matrix);
        });
        m.instanceMatrix.needsUpdate = true;
        (beam.material as MeshBasicMaterial).opacity = smooth((t - 2.6) / 0.8) * (0.5 + Math.sin(t * 3) * 0.12) * (1 - smooth(out * 2));
      };
      s.mode = (t) => (t > 2.6 && t < 5 ? "cheer" : "idle");
    } else if (s.id === "packs") {
      // Kürsü: ilk üç paket
      const spots = [[0, 3, "#ff8a4c", "gold"], [-3, 2, "#cfd3ea", "iron"], [3, 1, "#c98a5c", "copper"]] as const, cols: { g: Group; h: number; i: number }[] = [];
      w.packs.slice(0, 3).forEach((p, i) => {
        const [x, h, c, top] = spots[i], g = new Group(), blocks: Block[] = [];
        for (let a = 0; a < 3; a++) for (let d = 0; d < 3; d++) for (let y = 0; y < h; y++) blocks.push({ x: a, y, z: d, b: y === h - 1 ? top : "quartz" });
        const stand = build(this.pack, blocks);
        stand.position.set(-1.5, 0, -1.5);
        g.add(stand);
        const no = label(String(i + 1), { height: 1 });
        no.position.set(0, h / 2, 1.6);
        no.scale.multiplyScalar(0.9);
        g.add(no);
        const cv = document.createElement("canvas");
        cv.width = cv.height = 64;
        const c2 = cv.getContext("2d")!;
        c2.fillStyle = c;
        c2.fillRect(0, 0, 64, 64);
        c2.fillStyle = "#1b1040";
        c2.font = '800 40px "Bricolage Grotesque Variable", sans-serif';
        c2.textAlign = "center";
        c2.textBaseline = "middle";
        c2.fillText(p.name.slice(0, 1).toLocaleUpperCase(locale()), 32, 35);
        const tex = new CanvasTexture(cv), cube = new Mesh(new BoxGeometry(1.1, 1.1, 1.1), new MeshLambertMaterial({ map: tex }));
        const icon = this.cfg.icons[i];
        if (icon) void loadImage(icon).then((img) => { c2.drawImage(img, 0, 0, 64, 64); tex.needsUpdate = true; this.once(); }).catch(() => {});
        cube.castShadow = true;
        cube.position.y = h + (i ? 1.15 : 3.4);
        cube.name = "cube";
        g.add(cube);
        g.position.set(x, 0, -2.2);
        root.add(g);
        cols.push({ g, h, i });
      });
      s.me = [0, 3, -2.2];
      s.shift = 0.24;
      s.cam = [-0.8, 3.8, 15.5];
      s.look = [0, 3.1, 0];
      const cue = cues([1.5, 2.3, 3.1].map((at, i) => [at, () => this.burst(s.x + [-2, 2, 0][i], 5.6, -1.6, 44, ["#ff8a4c", "#ffc552", "#5ee2d6", "#8f7cff", "#fff"], { up: 5, wide: 4, g: 6, life: 2, size: 0.15, floor: 0.05 })]));
      s.update = (t, out) => {
        cue(t);
        for (const { g, i } of cols) {
          // Birincinin sütunu hazır bekler: karakter üstüne zıplar
          const k = i === 0 ? 1 : backOut((t - 0.15 - i * 0.22) / 0.7);
          g.scale.set(1, Math.max(0.001, k), 1);
          const cube = g.getObjectByName("cube")!, c = backOut((t - 0.5 - i * 0.15) / 0.6) * (1 - out);
          cube.scale.setScalar(Math.max(0.001, c));
          cube.rotation.y = t * 0.9 + i;
          cube.position.y = spots[i][1] + (i ? 1.05 : 4.1) + Math.sin(t * 2 + i) * 0.14;
        }
      };
      s.mode = (t) => (t < 4.4 ? "cheer" : t < 6.6 ? "wave" : "idle");
    } else if (s.id === "hours") {
      // Şehir: 24 kule, her biri bir saat
      const max = Math.max(...w.hours, 1), peak = peakHour(w) ?? 0, towers: Group[] = [], tall = w.hours.map((v) => Math.max(1, Math.round((v / max) * 11)) / 2);
      tall.forEach((h, i) => {
        const a = mix(-1.2, 1.2, i / 23), g = new Group(), hot = i === peak;
        const body = build(this.pack, Array.from({ length: h * 2 }, (_, y): Block => ({ x: 0, y, z: 0, b: hot ? (y % 2 ? "shroom" : "copper") : y && hash(i, y, 3) > 0.55 ? "lamp" : "tiles" })), 0.5);
        body.position.set(-0.25, 0, -0.25);
        g.add(body);
        g.position.set(Math.sin(a) * 5.4, 0, 1 - Math.cos(a) * 5);
        g.rotation.y = -a;
        if (i % 6 === 0 || hot) {
          const l = label(`${String(i).padStart(2, "0")}:00`, { height: hot ? 0.78 : 0.5, bg: hot ? "#ff8a4c" : undefined, color: hot ? "#1b0f33" : "#fff" });
          l.position.set(0, h + 0.7, 0);
          l.name = "tag";
          g.add(l);
        }
        root.add(g);
        towers.push(g);
      });
      s.me = [0, 0, 0.8];
      s.face = 0;
      s.shift = 0.21;
      s.cam = [0, 3.8, 18];
      s.look = [0, 3, -2];
      s.update = (t, out) => {
        towers.forEach((g, i) => { g.scale.y = Math.max(0.001, backOut((t - 0.1 - i * 0.065) / 0.75) * (1 - smooth(out))); g.getObjectByName("tag")?.scale.setY((i === peak ? 0.78 : 0.5) / Math.max(0.05, g.scale.y)); });
        this.lamps[0].position.set(s.x + towers[peak].position.x * 0.8, 3, towers[peak].position.z + 2);
      };
      s.mode = (t) => (t < 3 ? "look" : t < 5 ? "wave" : "idle");
    } else if (s.id === "distance") {
      // Koşu: levhalar yolun ne kadarının geride kaldığını yazar
      const km = w.stats.distanceCm / 1e5;
      for (let i = 1; i <= 4; i++) {
        const g = new Group(), l = label(`${num((km * i) / 4, km < 20 ? 1 : 0)} km`, { height: 0.72, color: "#1c1208" });
        g.add(texBox(this.pack, "oak_log", 0.2, 1.7, 0.2, 0, 0.85, 0), texBox(this.pack, i === 4 ? "gold" : "planks", Math.max(2.1, l.scale.x + 0.4), 1, 0.18, 0, 2, 0));
        l.position.set(0, 2, 0.45);
        g.add(l);
        g.position.set(i * 8 - 2, 0, -3.1);
        root.add(g);
      }
      s.me = [0, 0, 0];
      s.face = PI / 2;
      s.shift = 0.2;
      s.cam = [1.4, 2.5, 13];
      s.look = [0.4, 2.7, 0];
      let puff = 0;
      s.update = (t, _out, dt) => {
        puff += dt;
        if (t < 9.4 && puff > 0.13) { puff = 0; this.burst(this.me.root.position.x - 0.3, 0.06, 0, 2, ["#e0bf98", "#cda67c"], { up: 1.3, wide: 0.7, g: 4, life: 0.5, size: 0.13 }); }
      };
      s.mode = (t) => (t < 9.4 ? "run" : "cheer");
    } else if (s.id === "fight") {
      this.cavern(s, root);
      // En çok öldürdükleri sırayla karanlıktan çıkar
      const ids = (w.stats.mobs.length ? w.stats.mobs : [{ id: "minecraft:zombie" }]).map((m) => m.id);
      const foes = ids.slice(0, 4).map((id): Foe => { const c = new Creature(this.pack, id, 3.6, (n) => item(this.pack, n)); return { root: c.root, tall: c.tall, step: (clock, _dt, go) => c.walk(clock, go), hurt: (v) => c.hurt(v) }; });
      s.me = [-2.2, 0, 0.6];
      s.face = PI / 2 - 0.25;
      s.shift = 0.22;
      s.cam = [0.4, 2.8, 11.6];
      s.look = [0, 2.1, 0];
      s.update = this.arena(s, root, foes, ["#b3202c", "#d8434c", "#fff"]);
      s.mode = () => "fight";
    } else if (s.id === "duel") {
      // Arena: öldürdüğü oyuncular, kendi adları ve skinleriyle
      const wall: Block[] = [];
      for (let k = -13; k <= 13; k++) {
        const a = (k / 13) * 1.5, x = Math.round(Math.sin(a) * 9), z = Math.round(1 - Math.cos(a) * 8);
        for (let y = 0; y < (k % 4 ? 2 : 3); y++) if (!wall.some((b) => b.x === x && b.y === y && b.z === z)) wall.push({ x, y, z, b: hash(x, y, z) > 0.3 ? "stone_bricks" : "cobble" });
      }
      for (const [x, z] of [[-7, -3], [-6, -3], [7, -2]]) wall.push({ x, y: 0, z, b: "hay" });
      root.add(build(this.pack, wall));
      for (const b of wall.filter((b) => b.y === 2)) this.torch(root, b.x + 0.5, 3, b.z + 0.5);
      const names = w.duel.rivals.length ? w.duel.rivals.slice(0, 5).map((r) => r.name) : ["", "", ""];
      const foes = names.map((n): Foe => { const p = this.person(n); p.hold(item(this.pack, "i_iron")); return { root: p.root, tall: 2, tag: p.tag, step: (clock, dt, go) => p.pose(go ? "charge" : "idle", clock, dt), hurt: (v) => p.hurt(v) }; });
      s.me = [-2.2, 0, 0.6];
      s.face = PI / 2 - 0.25;
      s.shift = 0.22;
      s.cam = [0.4, 3, 12.5];
      s.look = [0, 2.3, 0];
      s.update = this.arena(s, root, foes, ["#b3202c", "#d8434c", "#fff"]);
      s.mode = () => "fight";
    } else if (s.id === "places") {
      const top = w.places[0], home = this.house(1);
      home.position.set(-3, 0, -9);
      root.add(home);
      if (top?.server) for (const [x, z] of [[6, -13], [-13, -12]] as const) { const h = this.house(Math.round(x)); h.position.set(x, 0, z); root.add(h); }
      const sign = top ? label(top.name, { height: 0.7, bg: "rgba(12,10,38,.8)" }) : null;
      if (sign) { sign.position.set(0.5, 9.3, -4); root.add(sign); }
      s.me = [3.9, 0, 0.6];
      s.face = -0.5;
      s.shift = 0.23;
      s.cam = [1, 3.8, 18];
      s.look = [1, 4.1, -2];
      let smoke = 0;
      s.update = (t, out, dt) => {
        if (sign) sign.position.y = 9.3 + (1 - backOut((t - 0.5) / 0.6)) * 3, sign.material.opacity = smooth((t - 0.5) / 0.4) * (1 - out);
        if ((smoke += dt) > 0.22) { smoke = 0; this.burst(s.x + 2.5, 9.2, -7.5, 1, ["#c9c6e0", "#a9a6c8"], { up: 1.5, wide: 0.4, g: -0.5, life: 2.4, size: 0.42, floor: 0 }); }
        this.lamps[0].position.set(s.x + 1.2, 2.2, -2.6);
      };
      s.mode = (t) => (t < 3 ? "wave" : "idle");
    } else if (s.id === "mates") {
      // Kamp ateşi: aynı dünyada oynadığı kişiler, kendi adlarıyla
      for (const [x, y, z, turn] of [[-0.5, 2, 0, 0], [0.5, 2, 0, 0], [0, 5, -0.5, 1], [0, 5, 0.5, 1]]) {
        const l = pxBox(this.pack, "fire_log", [4, 4, 16], [0, 0, 16, 4], [0, 0, 16, 4], [0, 4, 4, 4]);
        l.position.set(x * 0.72, y / 16 + 0.02, -1.6 + z * 0.72);
        l.rotation.y = turn * (PI / 2);
        root.add(l);
      }
      const flame = this.pack.texture("fire").clone(), img = flame.image as HTMLCanvasElement, frames = Math.max(1, Math.round(img.height / img.width));
      flame.repeat.set(1, 1 / frames);
      flame.needsUpdate = true;
      const f = new Mesh(crossGeometry(), new MeshBasicMaterial({ map: flame, alphaTest: 0.4, side: DoubleSide, fog: false }));
      f.position.set(0, 0.3, -1.6);
      f.scale.set(1.5, 1.5, 1.5);
      root.add(f);
      this.fire.push({ m: f, frames });
      const h = new Sprite(this.halo);
      h.position.set(0, 1, -1.5);
      h.scale.setScalar(9);
      root.add(h);
      const n = w.mates.length, pals = w.mates.map((p, i) => {
        const f = this.person(p.name), a = n === 1 ? 0.75 : mix(-1.45, 0.8, i / (n - 1)), R = 3.5;
        f.root.position.set(Math.sin(a) * R, 0, -1.9 - Math.cos(a) * R * 0.72);
        f.root.rotation.y = Math.atan2(-f.root.position.x, -1.6 - f.root.position.z) * 0.8;
        if (f.tag) { f.lifted = (i % 2) * 0.5; f.tag.scale.multiplyScalar(1.1); }
        root.add(f.root);
        return f;
      });
      s.me = [3, 0, 0.1];
      s.face = -1.5;
      s.shift = 0.235;
      s.cam = [0.2, 3.9, 13.5];
      s.look = [0, 2.2, -1.6];
      let ember = 0;
      s.update = (t, _o, dt) => {
        for (const { m, frames } of this.fire) ((m.material as MeshBasicMaterial).map as Texture).offset.y = 1 - ((Math.floor(this.clock * 16) % frames) + 1) / frames;
        pals.forEach((p, i) => {
          const k = backOut((t - 0.3 - i * 0.22) / 0.55);
          p.root.scale.setScalar(Math.max(0.001, k));
          p.pose(t < 2.2 + i * 0.25 && t > 0.6 ? "wave" : "sit", this.clock + i * 1.7, dt);
        });
        if ((ember += dt) > 0.12) { ember = 0; this.burst(s.x, 1, -1.6, 1, ["#ffc552", "#ff8a4c"], { up: 2.6, wide: 0.6, g: -0.6, life: 1.5, size: 0.08, floor: 0 }); }
        this.lamps[0].position.set(s.x, 1.7, -0.9);
        this.lamps[1].position.set(s.x, 2.2, -2.6);
      };
      s.mode = (t) => (t < 2.4 ? "wave" : "sit");
    } else if (s.id === "persona") {
      const base: Block[] = [];
      for (let x = 0; x < 3; x++) for (let z = 0; z < 3; z++) base.push({ x, y: 0, z, b: "gold" });
      const stand = build(this.pack, base);
      stand.position.set(-1.5, 0, -1.5);
      root.add(stand);
      const orbit = Array.from({ length: 26 }, (_, i) => { const b = box(0.17, 0.17, 0.17, lit(["#ff8a4c", "#ffc552", "#8f7cff", "#5ee2d6"][i % 4])); b.castShadow = false; root.add(b); return b; });
      const h = new Sprite(this.halo);
      h.scale.setScalar(12);
      h.position.set(0, 2.3, -2.5);
      root.add(h);
      s.me = [0, 1, 0];
      s.face = 0.95;
      s.cam = [0, 2.5, 9.4];
      s.look = [0, 2.4, 0];
      s.shift = 0.23;
      const cue = cues([[0.9, () => this.burst(s.x, 1.2, 0, 60, ["#ff8a4c", "#ffc552", "#8f7cff", "#5ee2d6", "#fff"], { up: 7, wide: 4.6, g: 9, life: 1.8, floor: 0.05 })]]);
      s.update = (t, out) => {
        cue(t);
        const k = smooth((t - 0.6) / 1.2) * (1 - out);
        orbit.forEach((b, i) => {
          const u = (i / orbit.length + t * 0.05) % 1, a = u * PI * 6 + t * 0.7;
          b.position.set(Math.sin(a) * 2.2 * k, 0.8 + u * 4.2, Math.cos(a) * 2.2 * k);
          b.rotation.set(t + i, t * 1.3, 0);
          b.scale.setScalar(Math.max(0.001, Math.sin(u * PI) * k));
        });
        this.lamps[0].position.set(s.x - 2.5, 3.4, 3);
        this.lamps[1].position.set(s.x + 3, 2.4, -2);
      };
      s.mode = (t) => (t > 0.5 && t < 1.7 ? "cheer" : "hero");
    } else if (s.id === "share") {
      s.me = [-0.6, 0, 1.2];
      s.face = 0.25;
      s.cam = [0, 2.6, 13];
      s.look = [0, 3, 0];
      s.shift = 0.06;
      const cue = cues([0.5, 1.1, 1.9].map((at, i) => [at, () => this.burst(s.x + [-1.5, 3, 0][i], 6.2, -1, 48, ["#ff8a4c", "#ffc552", "#5ee2d6", "#8f7cff", "#fff"], { up: 4, wide: 5, g: 5, life: 2.4, size: 0.15, floor: 0.05 })]));
      s.update = cue;
      s.mode = (t) => (t < 2.6 ? "cheer" : t < 5.5 ? "wave" : "idle");
    }
    s.update(-1, 0, 0);
  }

  /** Oyundaki gibi tam boy bir ev: kaldırım taşı temel, kütük köşeler, tahta duvar, ladin çatı */
  private house(seed: number) {
    const b: Block[] = [], W = 7, D = 6, H = 4, g = new Group(), glass: [number, number][] = [];
    for (let x = 0; x < W; x++) for (let z = 0; z < D; z++) for (let y = 0; y < H; y++) {
      if (x > 0 && x < W - 1 && z > 0 && z < D - 1) continue;
      const corner = (x === 0 || x === W - 1) && (z === 0 || z === D - 1), front = z === D - 1;
      if (front && x === 3 && y < 2) { b.push({ x, y, z, b: y ? "door_top" : "door_low" }); continue; }
      if (front && (x === 1 || x === 5) && (y === 1 || y === 2)) { glass.push([x, y]); b.push({ x, y, z, b: "glass" }); continue; }
      b.push({ x, y, z, b: corner ? "oak" : y === 0 ? "cobble" : "planks" });
    }
    for (let i = 0; i < 4; i++) for (let x = -1; x <= W; x++) for (const z of [i - 1, D - i]) b.push({ x, y: H + i - 1 + +(i > 0 || z < 0 || z >= D), z, b: "spruce" });
    for (let i = 1; i < 3; i++) for (let z = i; z < D - i; z++) for (const x of [0, W - 1]) b.push({ x, y: H + i - 1, z, b: "planks" });
    for (let y = H; y < H + 5; y++) b.push({ x: W - 2, y, z: 1, b: seed % 2 ? "bricks" : "cobble" });
    // Çatı duvarla çakışan blokları örtmesin
    const one = new Map(b.map((x) => [`${x.x},${x.y},${x.z}`, x]));
    g.add(build(this.pack, [...one.values()]));
    for (const [x, y] of glass) { const p = new Mesh(new BoxGeometry(1, 1, 0.1), this.bulb); p.position.set(x + 0.5, y + 0.5, D - 0.7); g.add(p); }
    for (const x of [1.5, 5.5]) { const h = new Sprite(this.halo); h.position.set(x, 2, D + 0.4); h.scale.setScalar(4); g.add(h); }
    for (const x of [2.5, 4.5]) this.torch(g, x, 2, D + 0.12);
    return g;
  }

  /** Kuyu ve mağara: karakter patikadaki çukurdan aşağı düşer */
  private cavern(s: Station, root: Group) {
    const X = 22, roof = (x: number, z: number) => 8 + Math.floor(noise(x * 0.2 + 4, z * 0.24) * 5) - (Math.abs(x) > 12 ? Math.floor((Math.abs(x) - 12) / 2) : 0);
    const floor = (x: number, z: number) => (z < -5 ? Math.floor(clamp01((-z - 5) / 6) * noise(x * 0.16, z * 0.2) * 5) : 0);
    const back = (x: number, y: number) => -12 + Math.floor(noise(x * 0.18, y * 0.22 + 7) * 3);
    const shaft = (x: number, z: number) => Math.abs(x) <= 1 && Math.abs(z) <= 1;
    const rock = (x: number, y: number, z: number) => y < floor(x, z) || z <= back(x, y) || Math.abs(x) >= X || (y >= roof(x, z) && y < roof(x, z) + 3 && !shaft(x, z) && z < 3) || (y > 14 && !shaft(x, z) && z <= -2);
    const ore: BlockName[] = ["ore_diamond", "ore_gold", "ore_iron", "ore_redstone", "ore_lapis"], blocks: Block[] = [];
    const add = (x: number, y: number, z: number) => blocks.push({ x, y, z, b: hash(x, y, z) > 0.965 ? ore[Math.floor(hash(z, x, y) * 5)] : noise(x * 0.21 + 30, y * 0.25 + z * 0.3) > 0.58 ? "cobbled" : "deep" });
    for (let x = -X; x <= X; x++) {
      for (let z = -13; z < 9; z++) {
        for (let y = floor(x, z) - 1; y >= -2; y--) add(x, y, z);
        if (z < 3) for (let y = roof(x, z); y < roof(x, z) + 3; y++) if (!shaft(x, z)) add(x, y, z);
      }
      for (let y = 0; y < 15; y++) for (let z = back(x, y); z > back(x, y) - 2; z--) add(x, y, z);
      for (let y = 11; y < -DEEP - 2; y++) add(x, y, -2);
    }
    const m = blockMesh(this.pack, blocks, rock);
    m.castShadow = false;
    root.add(m);
    // meşaleler
    for (const [x, y, z] of [[-7.5, 2.2, -8.6], [5.5, 2.8, -8.6], [12, 2, -8.4], [-2.5, 15, -0.8], [2.5, 20, -0.8], [-2.5, 25, -0.8], [2.5, 30, -0.8]]) this.torch(root, x, y, z);
    this.lamps[1].userData.cave = [s.x + 4, s.y + 3.4, 1.5];
  }

  // ───────── Hareket ─────────

  show(i: number, sun: [number, number]) {
    if (i === this.at || !this.stations[i]) return;
    const s = this.stations[i], first = this.at < 0;
    this.sun[0] = sun[0];
    this.sun[1] = sun[1];
    if (first || this.cfg.still) {
      if (!first) this.stations[this.at].update(-1, 0, 0);
      this.trip = null;
      this.base.set(s.x, s.y, 0);
      this.me.root.position.set(s.x + s.me[0], s.y + s.me[1], s.me[2]);
      this.me.root.rotation.y = s.face;
      this.shift = s.shift;
      this.eye.fromArray(s.cam);
      this.aim.fromArray(s.look);
    } else {
      const from = this.stations[this.at];
      this.stations.forEach((o, k) => k !== this.at && k !== i && o.update(-1, 0, 0));
      const far = Math.abs(s.x - this.base.x), dur = from.cave || s.cave ? 3 : Math.min(2.6, 1.5 + far / 60);
      this.trip = { from: this.me.root.position.clone(), base: this.base.clone(), cave: from.cave, at: this.at, t: 0, dur };
    }
    this.at = i;
    this.since = this.cfg.still ? 99 : 0;
    this.equip(s);
    if (this.cfg.still) this.once();
  }

  private equip(s: Station) {
    const who = persona(this.cfg.data);
    const P = this.pack, light = () => inHand(lantern(P), 13, -12);
    if (s.id === "fight" || s.id === "duel") this.me.hold(item(P, "i_sword"));
    else if (s.id === "persona") this.me.hold(({ miner: () => item(P, "i_pick"), fighter: () => item(P, "i_sword"), explorer: light, social: light, owl: light, crafter: () => { const m = new Mesh(new BoxGeometry(1, 1, 1), (["table_side", "table_side", "table_top", "planks", "table_front", "table_front"] as TileName[]).map((t) => P.mat(t, false))); return inHand(m, 7, -4); } })[who]());
    else this.me.hold(null);
  }

  /** Karakterin ve kameranın yeri; dönüş: koşu hızı ve duruş */
  private travel(dt: number): { mode: Mode; speed: number } {
    const s = this.stations[this.at], p = this.me.root.position, home = [s.x + s.me[0], s.y + s.me[1], s.me[2]];
    let mode = s.mode(this.since), face = s.face, speed = 1;
    if (this.trip) {
      const T = this.trip;
      T.t = Math.min(1, T.t + dt / T.dur);
      const t = T.t, right = s.x >= T.base.x ? 1 : -1, x0 = p.x;
      if (s.cave) {
        // koş, çukura düş, in
        const a = smooth(t / 0.42), b = clamp01((t - 0.4) / 0.5);
        p.x = t < 0.9 ? mix(T.from.x, s.x, a) : mix(s.x, home[0], smooth((t - 0.9) / 0.1));
        p.z = mix(T.from.z, t < 0.9 ? 0 : home[2], t < 0.9 ? a : smooth((t - 0.9) / 0.1));
        p.y = b > 0 ? mix(0, home[1], b * b * (1.6 - 0.6 * b)) : mix(T.from.y, 0, smooth(t / 0.12)) + Math.sin(clamp01((t - 0.3) / 0.12) * PI) * 0.9;
        this.base.set(mix(T.base.x, s.x, a), mix(0, s.y, b * b * (1.6 - 0.6 * b)), 0);
        mode = b > 0 ? "fall" : "run";
        if (t >= 1) this.burst(home[0], home[1] + 0.1, home[2], 30, ["#4c437c", "#6a5fa0", "#3d3566"], { up: 3, wide: 4 });
      } else if (T.cave) {
        // yukarı fırla, patikaya in, koş
        const a = clamp01(t / 0.46), up = 1 - (1 - a) * (1 - a), b = smooth((t - 0.44) / 0.56);
        p.x = t < 0.42 ? mix(T.from.x, T.base.x, smooth(t / 0.1)) : mix(T.base.x, home[0], b);
        p.z = mix(t < 0.42 ? mix(T.from.z, 0, smooth(t / 0.1)) : 0, home[2], b);
        p.y = t < 0.46 ? mix(T.from.y, 2.4, up) : mix(2.4, 0, bounceOut((t - 0.46) / 0.14)) + home[1] * smooth((t - 0.86) / 0.14);
        this.base.set(mix(T.base.x, s.x, b), t < 0.46 ? mix(T.base.y, 0, up) : 0, 0);
        mode = t < 0.54 ? "fall" : "run";
      } else {
        const e = t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t);
        p.x = mix(T.from.x, home[0], e);
        p.z = mix(mix(T.from.z, 0, smooth(t / 0.2)), home[2], smooth((t - 0.75) / 0.25));
        const hop = clamp01((t - 0.8) / 0.2);
        p.y = T.from.y * (1 - smooth(t / 0.14)) + home[1] * smooth(hop * 1.25) + (home[1] > 0.5 ? Math.sin(hop * PI) * 1.4 : 0) + (T.from.y > 0.5 ? Math.sin(clamp01(t / 0.16) * PI) * 0.8 : 0);
        this.base.set(mix(T.base.x, s.x, e), 0, 0);
        mode = t > 0.97 ? mode : "run";
        if (Math.floor(t * 14) !== Math.floor((t - dt / T.dur) * 14) && p.y < 0.1) this.burst(p.x, 0.06, p.z, 2, ["#e0bf98", "#cda67c"], { up: 1.4, wide: 0.8, g: 5, life: 0.5, size: 0.14 });
      }
      speed = clamp01(Math.abs(p.x - x0) / Math.max(dt, 1e-4) / 9) * 0.7 + 0.75;
      if (mode === "run") face = right * (PI / 2);
      if (t >= 1) this.trip = null;
    } else if (s.run) {
      const d = this.cfg.still ? 0 : Math.min(s.run, this.since * 3.6);
      p.set(home[0] + d, home[1], home[2]);
      this.base.set(s.x + d, 0, 0);
    } else {
      p.set(home[0], home[1], home[2]);
      this.base.set(s.x, s.y, 0);
    }
    let d = face - this.me.root.rotation.y;
    d = Math.atan2(Math.sin(d), Math.cos(d));
    this.me.root.rotation.y += d * (this.cfg.still ? 1 : 1 - Math.exp(-dt * 9));
    return { mode, speed };
  }

  private light(s: Station, f: number) {
    const L = LIGHT[s.cave && this.base.y < -8 ? "cave" : s.phase], sky = LOOKS[s.phase];
    this.key.color.lerp(new Color(L.key), f);
    this.key.intensity = mix(this.key.intensity, L.k * PI, f);
    this.hemi.color.lerp(new Color(L.sky), f);
    this.hemi.groundColor.lerp(new Color(L.ground), f);
    this.hemi.intensity = mix(this.hemi.intensity, L.h * PI, f);
    this.fog.color.lerp(new Color(s.cave && this.base.y < -8 ? "#17122f" : sky.ridges[0]), f);
    this.fog.near = mix(this.fog.near, s.cave ? 14 : 34, f);
    this.fog.far = mix(this.fog.far, s.cave ? 40 : 86, f);
    this.halo.opacity = mix(this.halo.opacity, L.lamp * 0.6, f);
    this.bulb.color.lerp(new Color(L.lamp > 0.3 ? "#ffd58a" : "#d9c8b0"), f);
    const lamp = { fight: [26, 26], duel: [14, 14], mates: [13, 5], places: [6, 0], persona: [9, 9], hours: [10, 0] }[s.id] ?? [0, 0];
    this.lamps.forEach((l, i) => { l.intensity = mix(l.intensity, this.trip && this.trip.t < 0.6 ? 0 : lamp[i] * (1 + (s.id === "mates" ? Math.sin(this.clock * 11 + i) * 0.12 : 0)), f); });
    if (s.id === "fight" || s.id === "duel") {
      this.lamps[0].position.set(s.x - 6.5, s.y + 3.4, 2);
      this.lamps[1].position.set(s.x + 5, s.y + 3.6, 1.5);
    }
    const sx = (this.sun[0] - 50) / 50;
    this.key.position.set(this.base.x + sx * 15, this.base.y + 9 + (this.sun[1] / 100) * 12, 10);
    this.key.target.position.copy(this.base);
    const fly = this.flies.material as PointsMaterial;
    fly.opacity = mix(fly.opacity, s.phase === "night" ? 0.95 : s.phase === "dusk" && !s.cave ? 0.5 : 0, f);
  }

  private frame(dt: number) {
    if (this.at < 0 || this.dead) return;
    const s = this.stations[this.at], still = this.cfg.still;
    this.clock += dt;
    const go = this.travel(dt), T = this.trip;
    // Varmaya az kala bölüm kurulmaya başlar
    const ready = !T || T.t > 0.86;
    if (ready && !still) this.since += dt;
    s.update(ready ? this.since : -1, 0, dt);
    if (T) this.stations[T.at].update(50, clamp01(T.t * 3), dt);
    this.me.pose(go.mode, this.clock, still ? 9 : dt, go.speed);

    this.graze();

    const f = still ? 1 : 1 - Math.exp(-dt * 3.4), slowIn = still ? 0 : Math.min(1, this.since / 9);
    this.light(s, still ? 1 : 1 - Math.exp(-dt * 2.6));
    const wide = this.cam.aspect < 1.45 ? 1.45 / this.cam.aspect : 1;
    this.mouse.sx += (this.mouse.x - this.mouse.sx) * f;
    this.mouse.sy += (this.mouse.y - this.mouse.sy) * f;
    this.eye.x += (s.cam[0] - this.eye.x) * f;
    this.eye.y += (s.cam[1] - this.eye.y) * f;
    this.eye.z += (s.cam[2] * wide - this.eye.z) * f;
    this.aim.x += (s.look[0] - this.aim.x) * f;
    this.aim.y += (s.look[1] - this.aim.y) * f;
    this.aim.z += (s.look[2] - this.aim.z) * f;
    this.shift += (s.shift - this.shift) * f;
    // Bölüm boyunca kamera ağır ağır yaklaşır; yolculukta biraz geri çekilir
    const pull = 1 - slowIn * 0.09 + (T ? Math.sin(T.t * PI) * 0.16 : 0), sway = still ? 0 : Math.sin(this.clock * 0.32) * 0.35;
    this.cam.position.set(this.base.x + this.eye.x * pull + sway + this.mouse.sx * 0.8, this.base.y + mix(this.aim.y, this.eye.y, pull) - this.mouse.sy * 0.45, this.eye.z * pull);
    this.cam.lookAt(this.base.x + this.aim.x + (T ? 0 : this.mouse.sx * 0.15), this.base.y + this.aim.y, this.aim.z);
    const W = this.host.clientWidth || 1, H = this.host.clientHeight || 1;
    this.cam.setViewOffset(W, H, -W * this.shift, 0, W, H);

    this.clouds.position.x = this.base.x * 0.82 + (this.clock * 0.35) % 11;
    const pts = this.flies.geometry.getAttribute("position") as BufferAttribute, home = this.flies.userData.home as Float32Array;
    this.flies.position.x = this.base.x;
    for (let i = 0; i < pts.count; i++) pts.setXYZ(i, home[i * 3] + Math.sin(this.clock * 0.5 + i) * 0.9, home[i * 3 + 1] + Math.sin(this.clock * 0.8 + i * 2.3) * 0.5, home[i * 3 + 2] + Math.cos(this.clock * 0.4 + i) * 0.7);
    pts.needsUpdate = true;

    this.live.forEach((b, i) => {
      if (b.life > 0) {
        b.life -= dt;
        b.v.y -= b.g * dt;
        b.p.addScaledVector(b.v, dt);
        if (b.p.y < b.floor) { b.p.y = b.floor; b.v.set(b.v.x * 0.6, Math.abs(b.v.y) * 0.3, b.v.z * 0.6); }
      }
      this.tmp.position.copy(b.p);
      this.tmp.rotation.set(b.life * 5, b.life * 4 + i, 0);
      this.tmp.scale.setScalar(b.life > 0 ? b.s * Math.min(1, (b.life / b.max) * 3) : 0.0001);
      this.tmp.updateMatrix();
      this.bits.setMatrixAt(i, this.tmp.matrix);
    });
    this.bits.instanceMatrix.needsUpdate = true;
    this.gl.render(this.scene, this.cam);
  }

  private once = () => { if (this.cfg.still) this.frame(0); };

  private loop = (now: number) => {
    if (this.dead) return;
    this.raf = requestAnimationFrame(this.loop);
    const gap = now - (this.prev || now);
    this.prev = now;
    this.frame(Math.min(0.05, gap / 1000));
    // Zayıf ekran kartında önce çözünürlük, sonra gölge düşer
    if (gap > 0 && gap < 400) this.slow = this.slow * 0.97 + (gap > 27 ? 1 : 0) * 0.03;
    if (this.slow > 0.6 && this.quality > 0) {
      this.quality--;
      this.slow = 0;
      if (!this.quality) this.key.castShadow = false;
      this.resize();
    }
  };

  private move = (e: PointerEvent) => {
    this.mouse.x = (e.clientX / window.innerWidth) * 2 - 1;
    this.mouse.y = (e.clientY / window.innerHeight) * 2 - 1;
  };

  private resize() {
    const w = this.host.clientWidth, h = this.host.clientHeight;
    if (!w || !h) return;
    this.gl.setPixelRatio(this.quality === 2 ? Math.min(window.devicePixelRatio, 1.75) : this.quality ? 1 : 0.8);
    this.gl.setSize(w, h);
    this.cam.aspect = w / h;
    this.cam.updateProjectionMatrix();
    this.once();
  }

  private fail = (e: Event) => {
    e.preventDefault();
    if (!this.dead) this.onFail();
  };

  dispose() {
    this.dead = true;
    cancelAnimationFrame(this.raf);
    this.watch.disconnect();
    window.removeEventListener("pointermove", this.move);
    this.gl.domElement.removeEventListener("webglcontextlost", this.fail);
    this.scene.traverse((o) => {
      const m = o as Mesh;
      m.geometry?.dispose();
      for (const x of m.material ? (Array.isArray(m.material) ? m.material : [m.material]) : []) {
        (x as Material & { map?: Texture | null }).map?.dispose();
        x.dispose();
      }
    });
    this.gl.dispose();
    this.gl.forceContextLoss();
    this.gl.domElement.remove();
  }
}
