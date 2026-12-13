import { useEffect, useRef } from "react";
import { FunctionAnimation, SkinViewer, type PlayerObject } from "skinview3d";
import { AmbientLight, BoxGeometry, CanvasTexture, CircleGeometry, DirectionalLight, DoubleSide, Group, HemisphereLight, Mesh, MeshBasicMaterial, MeshLambertMaterial, MeshStandardMaterial, NearestFilter, PCFSoftShadowMap, PlaneGeometry, ShadowMaterial, TorusGeometry } from "three";
import type { AshiMood } from "@/lib/ashi";
import { useAshi } from "@/stores/ashi";
import { useSettings } from "@/stores/settings";
import { onRestChange, resting } from "@/lib/rest";
import { tx } from "@/lib/i18n";

/**
 * Ashi — AshiWest skinli, Minecraft formatında 3D maskot.
 *
 * Tüm pozlar tek bir FunctionAnimation içinde, her karede sıfırdan hesaplanır; böylece ruh hali değişince
 * eski pozdan artık kalmaz. Hedef poz doğrudan uygulanmaz: her eklem, ruh haline göre ayarlı bir yay-sönümleyici
 * (spring) ile hedefe gider. Bu sayede
 *  - canlı hareketlerde (zıplama, selam) hafif aşma ve oturma,
 *  - yavaş hareketlerde (üzgün, düşünme) yumuşak akış,
 *  - kare hızından bağımsız davranış
 * elde edilir. Üstüne: imleci izleyen kafa, tıklayınca tepki, ezilme-uzama (squash & stretch), zemin gölgesi,
 * boştayken küçük jestler (göz gezdirme, gerinme) eklenir.
 */

interface Ctx {
  /** Bu ruh halinin başlangıcından bu yana geçen süre (sn) */
  lt: number;
  lens: Group;
  apple: Group;
}
type Pose = (p: PlayerObject, t: number, c: Ctx) => void;

// ───────── yardımcılar ─────────
const clamp = (v: number, a: number, b: number) => Math.min(b, Math.max(a, v));
const lerp = (a: number, b: number, k: number) => a + (b - a) * k;
const smooth = (a: number, b: number, v: number) => {
  const k = clamp((v - a) / (b - a), 0, 1);
  return k * k * (3 - 2 * k);
};
/** Anahtar kareler arasında yumuşak geçiş: kf(u, [[0,0],[0.3,1],[1,0]]) */
const kf = (u: number, keys: [number, number][]) => {
  if (u <= keys[0][0]) return keys[0][1];
  for (let i = 1; i < keys.length; i++) {
    if (u <= keys[i][0]) {
      const [a, va] = keys[i - 1];
      const [b, vb] = keys[i];
      return lerp(va, vb, smooth(a, b, u));
    }
  }
  return keys[keys.length - 1][1];
};
/** Ayakların yere basış çizgisi (model merkezinden aşağı, birim) */
const FOOT = 16;
/** Ezilme-uzama: ayaklar yerde kalacak biçimde dikey ölçek (hacim yaklaşık korunur) */
const squash = (p: PlayerObject, sy: number) => {
  const sxz = 1 / Math.sqrt(sy);
  p.scale.set(sxz, sy, sxz);
  p.position.y += FOOT * (sy - 1);
};

const reset = (p: PlayerObject) => {
  const s = p.skin;
  for (const part of [s.head, s.body, s.leftArm, s.rightArm, s.leftLeg, s.rightLeg]) part.rotation.set(0, 0, 0);
  p.position.set(0, 0, 0);
  p.rotation.set(0, 0, 0);
  p.scale.set(1, 1, 1);
  s.leftArm.rotation.z = Math.PI * 0.02;
  s.rightArm.rotation.z = -Math.PI * 0.02;
};

/** Nefes: kollar ve omuzlar hafifçe kalkıp iner, kafa minik oynar; gövde çok az uzar. */
const breathe = (p: PlayerObject, t: number, amount = 1) => {
  const b = Math.sin(t * 2.2) * 0.04 * amount;
  p.skin.leftArm.rotation.z += b;
  p.skin.rightArm.rotation.z -= b;
  p.skin.head.rotation.x += Math.sin(t * 1.1) * 0.03 * amount;
  p.position.y += Math.sin(t * 2.2) * 0.04 * amount;
};

/** Ayakta kararlı duruş: ağırlık yavaşça bir ayaktan diğerine geçer. */
const sway = (p: PlayerObject, t: number, amount = 1) => {
  p.rotation.z += Math.sin(t * 0.55) * 0.018 * amount;
  p.position.x += Math.sin(t * 0.55) * 0.18 * amount;
  p.skin.body.rotation.y += Math.sin(t * 0.45) * 0.03 * amount;
};

/** Sağ kolu havaya kaldırıp sallar (selam). `r` 0→1: kolun yükselme ilerlemesi. */
const waveArm = (p: PlayerObject, t: number, r: number) => {
  p.skin.rightArm.rotation.x = lerp(p.skin.rightArm.rotation.x, Math.PI, r);
  p.skin.rightArm.rotation.z = lerp(p.skin.rightArm.rotation.z, Math.sin(t * 7.5) * 0.45 - 0.25, r);
};

/**
 * Basamakta oturuş (köşe maskotu). Minecraft bacakları bükülmez; bu yüzden oturuş, bacakların basamağın ön kenarından
 * öne ve biraz aşağı uzanmasıyla okunur. Ruh haline göre bacaklar sırayla sallanır, ara sıra biri tekme atar.
 */
const SEATED = new Set<AshiMood>(["sit", "sit-wave", "sit-cover", "sit-peek", "sleep", "eat", "scare", "land"]);
/** Basamağın üst yüzü (oyuncu birimi): kalça altı, uyluklar buraya değer */
const SEAT_Y = -6;
/** Basamağın ön kenarı: kalça ekseninin hemen önü; bacaklar buradan aşağı uzanır */
const SEAT_FRONT = 0.6;
const LEG_FWD = -1.3;
function seatLegs(p: PlayerObject, mood: AshiMood, t: number, lt: number) {
  const amp = ({ sit: 0.15, "sit-wave": 0.24, "sit-cover": 0.05, "sit-peek": 0.08, eat: 0.09, sleep: 0.02, scare: 0.06, land: 0 } as Partial<Record<AshiMood, number>>)[mood] ?? 0.12;
  const f = mood === "sit-wave" ? 3.4 : 1.9;
  let base = mood === "sleep" ? -1.2 : LEG_FWD;
  // İrkilince bacaklar havaya kalkar, sonra yavaşça iner
  if (mood === "scare") base -= 0.55 * kf(lt, [[0, 0], [0.08, 1], [0.6, 0.3], [1.3, 0]]);
  // Kenara konunca bacaklar bir kez öne savrulup oturur
  if (mood === "land") base -= 0.35 * kf(lt, [[0, 1], [0.12, 0.2], [0.3, 0]]);
  const kick = mood === "sit" ? Math.pow(Math.max(0, Math.sin(t * 0.9)), 14) * 0.42 : 0;
  p.skin.leftLeg.rotation.x = base + Math.sin(t * f) * amp;
  p.skin.rightLeg.rotation.x = base + Math.sin(t * f + Math.PI) * amp - kick;
  p.skin.leftLeg.rotation.z = 0.05;
  p.skin.rightLeg.rotation.z = -0.05;
}

/**
 * Ahşap basamak dokusu: özgün piksel tahtalar (4 px'lik tahtalar, aralarında koyu çizgi, ekler, damar).
 * Tohumlu rastgele: her açılışta aynı görünür.
 */
function plankTexture(w: number, h: number, seed: number): CanvasTexture {
  const c = document.createElement("canvas");
  c.width = w;
  c.height = h;
  const g = c.getContext("2d");
  let s = seed >>> 0;
  const rnd = () => (s = (Math.imul(s, 1664525) + 1013904223) >>> 0) / 4294967296;
  const tones = [[183, 139, 86], [170, 128, 77], [190, 146, 95], [163, 122, 72]];
  const joints = [[6], [2, 12], [9], [4, 14]];
  const put = (x: number, y: number, [r, gg, b]: number[], k = 1) => {
    if (!g) return;
    g.fillStyle = `rgb(${Math.round(r * k)},${Math.round(gg * k)},${Math.round(b * k)})`;
    g.fillRect(x, y, 1, 1);
  };
  for (let y = 0; y < h; y++) {
    const plank = Math.floor(y / 4);
    const row = y % 4;
    const base = tones[(plank + seed) % tones.length];
    let streak = 0;
    for (let x = 0; x < w; x++) {
      if (row === 3) put(x, y, [104, 76, 44]);
      else if (joints[plank % joints.length].includes(x)) put(x, y, [122, 89, 52]);
      else {
        if (streak <= 0 && rnd() < 0.16) streak = 2 + Math.floor(rnd() * 4);
        const k = streak-- > 0 ? 0.88 : row === 0 && rnd() < 0.35 ? 1.07 : 1 + (rnd() - 0.5) * 0.05;
        put(x, y, base, k);
      }
    }
  }
  const tex = new CanvasTexture(c);
  tex.magFilter = NearestFilter;
  tex.minFilter = NearestFilter;
  tex.generateMipmaps = false;
  return tex;
}

/** Oturma basamağı (yarım blok): alt orta noktası pivot; kurulurken aşağıdan büyüyerek belirir */
function makeSlab(): Group {
  const top = new MeshStandardMaterial({ map: plankTexture(16, 16, 7), roughness: 0.92, metalness: 0 });
  const side = new MeshStandardMaterial({ map: plankTexture(16, 8, 3), roughness: 0.92, metalness: 0 });
  const block = new Mesh(new BoxGeometry(16, 8, 16), [side, side, top, top, side, side]);
  block.position.y = 4;
  block.castShadow = true;
  block.receiveShadow = true;
  const g = new Group();
  g.add(block);
  g.position.set(0, SEAT_Y - 8, SEAT_FRONT - 8);
  g.visible = false;
  return g;
}

const POSES: Record<AshiMood, Pose> = {
  // Boşta: nefes + ağırlık aktarma + göz gezdirme; her ikinci turda gerinme
  idle: (p, t) => {
    breathe(p, t);
    sway(p, t);
    const g = t % 10;
    const cycle = Math.floor(t / 10);
    p.skin.head.rotation.y = Math.sin(t * 0.6) * 0.18;
    // 1) göz gezdirme: kafa hızla bir yana döner, bekler, döner
    if (g > 4 && g < 5.6) {
      const e = kf((g - 4) / 1.6, [[0, 0], [0.25, 1], [0.7, 1], [1, 0]]);
      const dir = cycle % 2 ? 1 : -1;
      p.skin.head.rotation.y += e * 0.55 * dir;
      p.skin.head.rotation.x += e * 0.06;
    }
    // 2) gerinme: kollar yukarı, kafa geriye, gövde yaylanır
    if (cycle % 2 === 1 && g > 8 && g < 9.8) {
      const e = kf((g - 8) / 1.8, [[0, 0], [0.35, 1], [0.65, 1], [1, 0]]);
      p.skin.leftArm.rotation.x = Math.PI * 0.92 * e;
      p.skin.rightArm.rotation.x = Math.PI * 0.92 * e;
      p.skin.leftArm.rotation.z = 0.18 * e;
      p.skin.rightArm.rotation.z = -0.18 * e;
      p.skin.head.rotation.x -= 0.28 * e;
      p.skin.body.rotation.x = -0.1 * e;
      squash(p, 1 + 0.035 * e);
    }
  },

  // Selam: kol sürerek kalkar, sallanır; hafif sıçrama, gövde sallanır, ayaklar sırayla hafifler
  wave: (p, t, c) => {
    breathe(p, t, 0.5);
    const r = smooth(0, 0.4, c.lt);
    const hop = Math.abs(Math.sin(t * 3.5));
    waveArm(p, t, r);
    p.skin.leftArm.rotation.x = -0.12 * Math.sin(t * 3.5);
    p.skin.head.rotation.z = (Math.sin(t * 1.5) * 0.08 + 0.1) * r;
    p.skin.head.rotation.x -= 0.08 * r;
    p.skin.body.rotation.y = Math.sin(t * 1.75) * 0.1 * r;
    p.skin.leftLeg.rotation.x = Math.sin(t * 3.5) * 0.1 * r;
    p.skin.rightLeg.rotation.x = -Math.sin(t * 3.5) * 0.1 * r;
    p.position.y += hop * 0.35 * r;
    squash(p, 1 - 0.02 * (1 - hop) * r);
  },

  // Düşünme: el çenede, parmak vurur, kafa yan yan yatar; ara sıra onaylar gibi başını sallar
  think: (p, t, c) => {
    breathe(p, t);
    c.lens.visible = true;
    const nod = Math.pow(Math.max(0, Math.sin(t * 1.26)), 8);
    p.skin.rightArm.rotation.x = -2.05 + Math.sin(t * 6) * 0.025;
    p.skin.rightArm.rotation.z = 0.55;
    p.skin.leftArm.rotation.x = -0.85;
    p.skin.leftArm.rotation.z = -0.5;
    p.skin.head.rotation.z = -0.14 + Math.sin(t * 0.45) * 0.08;
    p.skin.head.rotation.x = 0.1 + Math.sin(t * 1.3) * 0.04 + nod * 0.14;
    p.skin.head.rotation.y = -0.25 + Math.sin(t * 0.7) * 0.1;
    sway(p, t, 1.6);
    p.skin.leftLeg.rotation.x = Math.sin(t * 0.9) * 0.05;
    p.skin.rightLeg.rotation.x = -Math.sin(t * 0.9) * 0.05;
  },

  // İz sürme: büyüteç önde süpürür, kafa gövdeden önce döner, yerinde yürüyüş
  search: (p, t, c) => {
    c.lens.visible = true;
    const w = t * 6;
    const look = Math.sin(t * 1.4);
    p.skin.leftLeg.rotation.x = Math.sin(w) * 0.45;
    p.skin.rightLeg.rotation.x = -Math.sin(w) * 0.45;
    p.skin.leftArm.rotation.x = -Math.sin(w) * 0.4;
    p.skin.rightArm.rotation.x = -1.25 + Math.sin(w * 0.5) * 0.08;
    p.skin.rightArm.rotation.y = -0.2 + Math.sin(t * 1.4 - 0.35) * 0.3;
    p.skin.head.rotation.y = look * 0.55;
    p.skin.head.rotation.x = 0.18 + Math.sin(w * 2) * 0.02;
    p.skin.body.rotation.y = Math.sin(t * 1.4 - 0.5) * 0.2;
    p.skin.body.rotation.x = 0.06;
    p.position.y += Math.abs(Math.sin(w)) * 0.3;
  },

  // Çökme yakalandı: kurulur → vurur → sarsılır → toparlanır (düzgün zamanlı bonk)
  bonk: (p, t) => {
    const u = (t % 1.3) / 1.3;
    const wind = kf(u, [[0, 0], [0.28, 1], [0.34, 1], [0.42, 0]]); // geri kurulma
    const hit = kf(u, [[0, 0], [0.3, 0], [0.4, 1], [0.62, 1], [0.85, 0]]); // vuruş + bekleme
    const shake = Math.max(0, kf(u, [[0, 0], [0.4, 0], [0.43, 1], [0.7, 0]])) * Math.sin(t * 40);
    p.skin.rightArm.rotation.x = wind * 0.9 - hit * 2.0;
    p.skin.leftArm.rotation.x = 0.35 + wind * 0.3;
    p.skin.body.rotation.y = -wind * 0.22 + hit * 0.3;
    p.skin.body.rotation.x = -wind * 0.1 + hit * 0.08;
    p.skin.head.rotation.y = hit * 0.2;
    p.skin.head.rotation.x = hit * 0.1 + shake * 0.05;
    p.position.z = -hit * 0.9;
    p.position.x = shake * 0.12;
    squash(p, 1 - hit * 0.05);
  },

  // Suçlu bulundu: ardışık zıplayışlar; kollar dönüşümlü havaya; her dördüncü zıplayışta tam tur
  celebrate: (p, t) => {
    const period = 0.9;
    const idx = Math.floor(t / period);
    const u = (t % period) / period;
    const h = 4 * u * (1 - u); // 0→1→0 parabol
    // iniş ezilmesi ve kalkış uzaması
    const land = kf(u, [[0, 1], [0.12, 0], [1, 0]]);
    const launch = kf(u, [[0, 0], [0.14, 0], [0.26, 1], [0.5, 0]]);
    p.position.y += h * 1.3;
    const alt = idx % 2 ? 1 : -1;
    p.skin.leftArm.rotation.x = Math.PI - 0.25 * alt;
    p.skin.rightArm.rotation.x = Math.PI + 0.25 * alt;
    p.skin.leftArm.rotation.z = 0.35 + Math.sin(t * 11) * 0.18;
    p.skin.rightArm.rotation.z = -0.35 - Math.sin(t * 11 + 1) * 0.18;
    p.skin.leftLeg.rotation.x = h * 0.4;
    p.skin.rightLeg.rotation.x = -h * 0.3;
    p.skin.head.rotation.x = -0.2 + land * 0.2;
    p.skin.head.rotation.z = Math.sin(t * 5.5) * 0.1;
    if (idx % 4 === 3) p.rotation.y = smooth(0.05, 0.95, u) * Math.PI * 2;
    squash(p, 1 - land * 0.1 + launch * 0.07);
  },

  // ── Kurulum sihirbazı pozları ──
  // Kartın üst kenarında oturma: bacaklar sarkıp sallanır, ara sıra bir ayak tekmeler
  sit: (p, t) => {
    breathe(p, t);
    const kick = Math.pow(Math.max(0, Math.sin(t * 0.9)), 14);
    p.skin.rightLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 1.7) * 0.12 + kick * 0.5;
    p.skin.leftLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 1.7 + 1.4) * 0.12;
    p.skin.head.rotation.y = Math.sin(t * 0.6) * 0.2;
    p.skin.head.rotation.z = Math.sin(t * 0.4) * 0.05;
    // Ara sıra etrafa göz gezdirir: kafa bir yana döner, bekler, öbür yana geçer
    const g = t % 9;
    if (g > 5 && g < 8) {
      const e = kf((g - 5) / 3, [[0, 0], [0.18, 1], [0.5, 1], [0.62, -1], [0.85, -1], [1, 0]]);
      p.skin.head.rotation.y += e * 0.5;
      p.skin.head.rotation.x += Math.abs(e) * 0.05;
    }
    p.skin.rightArm.rotation.x = -0.25 + Math.sin(t * 1.7) * 0.03;
    p.skin.leftArm.rotation.x = -0.25;
    p.skin.body.rotation.y = Math.sin(t * 0.5) * 0.05;
  },

  // Şifre gizli: iki el gözlerin üstünde; omuzlar nefesle hafif kalkar, beden yavaşça sallanır
  "sit-cover": (p, t) => {
    const b = Math.sin(t * 2.2);
    p.skin.rightLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 1.7) * 0.05;
    p.skin.leftLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 1.7 + 1.4) * 0.05;
    p.skin.head.rotation.x = 0.12 + b * 0.015;
    p.skin.rightArm.rotation.x = -2.55 + b * 0.03;
    p.skin.rightArm.rotation.z = 0.55;
    p.skin.leftArm.rotation.x = -2.55 + b * 0.03;
    p.skin.leftArm.rotation.z = -0.55;
    p.rotation.z = Math.sin(t * 0.8) * 0.02;
    p.position.y += b * 0.1;
  },

  // Şifre gösteriliyor: bir el iner, kafa eğik; parmak arasından gizlice bakar, ara sıra kıkırdar
  "sit-peek": (p, t) => {
    const giggle = Math.pow(Math.max(0, Math.sin(t * 0.7)), 8) * Math.sin(t * 28);
    p.skin.rightLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 2.4) * 0.07;
    p.skin.leftLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 2.4 + 1.4) * 0.07;
    p.skin.head.rotation.x = 0.42 + Math.sin(t * 0.9) * 0.03;
    p.skin.head.rotation.y = -0.18 + Math.sin(t * 0.8) * 0.04;
    p.skin.rightArm.rotation.x = -0.95;
    p.skin.rightArm.rotation.z = 0.35 + Math.sin(t * 2) * 0.03;
    p.skin.leftArm.rotation.x = -2.25;
    p.skin.leftArm.rotation.z = -0.3 + Math.sin(t * 3.1) * 0.05;
    p.position.y += giggle * 0.08;
    p.rotation.z = giggle * 0.015;
  },

  // Oturarak selam (son adım)
  "sit-wave": (p, t, c) => {
    const r = smooth(0, 0.4, c.lt);
    p.skin.rightLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 2.2) * 0.18;
    p.skin.leftLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 2.2 + 1.4) * 0.18;
    p.skin.leftArm.rotation.x = -0.25;
    p.skin.rightArm.rotation.x = -0.25;
    waveArm(p, t, r);
    p.skin.head.rotation.z = (Math.sin(t * 1.5) * 0.08 + 0.1) * r;
    p.skin.body.rotation.y = Math.sin(t * 1.75) * 0.06 * r;
    p.position.y += Math.abs(Math.sin(t * 3.5)) * 0.12 * r;
  },

  // Koşu: öne eğik gövde, karşıt burulma, kafa dengede, ayak basışlarında hafif ezilme
  run: (p, t) => {
    const w = t * 14;
    p.skin.rightLeg.rotation.x = Math.cos(w) * 1.25;
    p.skin.leftLeg.rotation.x = Math.cos(w + Math.PI) * 1.25;
    p.skin.rightArm.rotation.x = Math.cos(w + Math.PI) * 1.4;
    p.skin.leftArm.rotation.x = Math.cos(w) * 1.4;
    p.skin.rightArm.rotation.z = -0.16;
    p.skin.leftArm.rotation.z = 0.16;
    p.skin.body.rotation.x = 0.22;
    p.skin.body.rotation.y = Math.cos(w) * 0.18;
    p.skin.head.rotation.y = -Math.cos(w) * 0.12;
    p.skin.head.rotation.x = -0.14 + Math.sin(w * 2) * 0.03;
    p.rotation.z = Math.sin(w) * 0.03;
    p.position.y += Math.abs(Math.cos(w)) * 1.2;
    squash(p, 1 - 0.03 * Math.pow(Math.cos(w), 2));
  },

  // Zıplama: çömelip hazırlanır → uzayarak fırlar → toplanır (karttan karta geçiş)
  jump: (p, _t, c) => {
    const u = c.lt;
    const crouch = kf(u, [[0, 0], [0.09, 1], [0.15, 0]]);
    const air = smooth(0.08, 0.26, u);
    p.skin.rightArm.rotation.x = lerp(0.7, -2.6, air) * 1 + crouch * 0.4;
    p.skin.leftArm.rotation.x = lerp(0.7, -2.6, air) + crouch * 0.4;
    p.skin.rightArm.rotation.z = lerp(0, -0.35, air);
    p.skin.leftArm.rotation.z = lerp(0, 0.35, air);
    p.skin.rightLeg.rotation.x = lerp(0, -0.7, smooth(0.3, 0.5, u));
    p.skin.leftLeg.rotation.x = lerp(0, 0.35, smooth(0.3, 0.5, u));
    p.skin.head.rotation.x = crouch * 0.15 - air * 0.1;
    squash(p, 1 - crouch * 0.14 + kf(u, [[0.1, 0], [0.22, 1], [0.5, 0]]) * 0.08);
  },

  // İniş: dizler esner, kollar dışa açılır, sonra toparlanır (sihirbazda zıplamanın sonunda)
  land: (p, _t, c) => {
    const e = 1 - smooth(0, 0.3, c.lt);
    p.skin.leftArm.rotation.x = 0.35 * e;
    p.skin.rightArm.rotation.x = 0.35 * e;
    p.skin.leftArm.rotation.z = 0.35 * e;
    p.skin.rightArm.rotation.z = -0.35 * e;
    p.skin.head.rotation.x = 0.12 * e;
    squash(p, 1 - 0.13 * e);
  },

  // Yakalanmış: tutulup taşınırken kollar havada, bacaklar sallanır, hafif uzar
  held: (p, t) => {
    const f = Math.sin(t * 7);
    p.skin.leftArm.rotation.x = Math.PI * 0.82 + f * 0.12;
    p.skin.rightArm.rotation.x = Math.PI * 0.82 - f * 0.12;
    p.skin.leftArm.rotation.z = 0.35 + Math.sin(t * 5) * 0.1;
    p.skin.rightArm.rotation.z = -0.35 - Math.sin(t * 5 + 1) * 0.1;
    p.skin.leftLeg.rotation.x = Math.sin(t * 6) * 0.35;
    p.skin.rightLeg.rotation.x = -Math.sin(t * 6) * 0.35;
    p.skin.head.rotation.x = -0.1;
    p.skin.head.rotation.z = Math.sin(t * 3) * 0.08;
    p.rotation.z = Math.sin(t * 4.5) * 0.07;
    squash(p, 1.07);
  },

  // Uyku: oturur, kafa düşük, eller dizde; yavaş nefes, ara sıra kafası düşüp toparlanır
  sleep: (p, t) => {
    const b = Math.sin(t * 1.3);
    const nod = Math.pow(Math.max(0, Math.sin(t * 0.37)), 12);
    p.skin.rightLeg.rotation.x = -Math.PI / 2;
    p.skin.leftLeg.rotation.x = -Math.PI / 2;
    p.skin.head.rotation.x = 0.62 + b * 0.03 + nod * 0.18;
    p.skin.head.rotation.y = 0.12;
    p.skin.head.rotation.z = 0.1;
    p.skin.body.rotation.x = 0.14 + b * 0.015;
    p.skin.rightArm.rotation.x = -0.6;
    p.skin.leftArm.rotation.x = -0.6;
    p.position.y += b * 0.15 - 0.4;
    squash(p, 1 + b * 0.008);
  },

  // Altın elma yer: kolu kaldırır, ısırır, çiğner; elma her ısırıkta küçülür
  eat: (p, t, c) => {
    const u = c.lt;
    const r = smooth(0, 0.5, u);
    const per = 0.95;
    const bites = Math.min(3, Math.floor(Math.max(0, u - 0.5) / per));
    const ph = (Math.max(0, u - 0.5) % per) / per;
    const toMouth = kf(ph, [[0, 0.4], [0.18, 1], [0.32, 1], [0.5, 0.3], [1, 0.4]]);
    const chew = ph > 0.2 && ph < 0.8 && bites < 3 ? Math.sin(u * 24) * 0.05 : 0;
    p.skin.rightLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 1.7) * 0.06;
    p.skin.leftLeg.rotation.x = -Math.PI / 2 + Math.sin(t * 1.7 + 1.4) * 0.06;
    p.skin.rightArm.rotation.x = lerp(-0.25, -1.75 - 0.4 * toMouth, r);
    p.skin.rightArm.rotation.z = lerp(-0.04, 0.45, r);
    p.skin.leftArm.rotation.x = -0.25;
    p.skin.head.rotation.x = 0.06 + chew + toMouth * 0.08 * r;
    p.skin.head.rotation.y = -0.08;
    c.apple.visible = u > 0.2 && bites < 3;
    const sz = 1 - bites * 0.3 - (bites < 3 ? Math.min(1, ph / 0.2) * 0.0 : 0);
    c.apple.scale.setScalar(Math.max(0.2, sz) * smooth(0.2, 0.5, u));
  },

  // Korkma: uyandırılınca irkilir — sıçrar, kollar havaya, kafa geriye, sonra titreyerek yatışır
  scare: (p, _t, c) => {
    const u = c.lt;
    const k = Math.max(0, 1 - u / 1.3);
    const burst = kf(u, [[0, 0], [0.07, 1], [0.4, 0.65], [1.3, 0.15]]);
    const jit = Math.sin(u * 60) * 0.07 * k;
    p.skin.rightLeg.rotation.x = -Math.PI / 2 + burst * 0.25;
    p.skin.leftLeg.rotation.x = -Math.PI / 2 + burst * 0.25;
    p.skin.leftArm.rotation.x = Math.PI * 0.8 * burst;
    p.skin.rightArm.rotation.x = Math.PI * 0.8 * burst;
    p.skin.leftArm.rotation.z = 0.7 * burst + jit;
    p.skin.rightArm.rotation.z = -0.7 * burst - jit;
    p.skin.head.rotation.x = -0.38 * burst;
    p.skin.head.rotation.y = jit * 2;
    p.skin.body.rotation.x = -0.2 * burst;
    p.rotation.z = jit * 0.6;
    p.position.y += 6 * kf(u, [[0, 0], [0.09, 1], [0.38, 0]]);
    squash(p, 1 + 0.14 * kf(u, [[0, 0], [0.07, 1], [0.3, 0]]));
  },

  // Çarptı: iki el kafada, gövde büzülür, titrer; ardından toparlanır
  ouch: (p, _t, c) => {
    const u = c.lt;
    const k = Math.max(0, 1 - u / 1.1);
    const jit = Math.sin(u * 70) * 0.05 * k;
    p.skin.leftArm.rotation.x = Math.PI * 0.92;
    p.skin.rightArm.rotation.x = Math.PI * 0.92;
    p.skin.leftArm.rotation.z = -0.3 + jit;
    p.skin.rightArm.rotation.z = 0.3 - jit;
    p.skin.head.rotation.x = 0.35 * k;
    p.skin.head.rotation.z = 0.12 * k + jit;
    p.skin.body.rotation.x = 0.18 * k;
    p.skin.leftLeg.rotation.x = 0.45 * k;
    p.skin.rightLeg.rotation.x = 0.25 * k;
    squash(p, 1 - 0.1 * kf(u, [[0, 0], [0.05, 1], [0.3, 0.2], [1, 0]]));
  },

  // Debelenme: "bırak beni!" — kollar ve bacaklar çılgınca çırpınır
  struggle: (p, t) => {
    p.skin.leftArm.rotation.x = Math.PI * 0.78 + Math.sin(t * 19) * 0.55;
    p.skin.rightArm.rotation.x = Math.PI * 0.78 + Math.sin(t * 19 + 2.4) * 0.55;
    p.skin.leftArm.rotation.z = 0.55 + Math.sin(t * 15) * 0.4;
    p.skin.rightArm.rotation.z = -0.55 - Math.sin(t * 15 + 1) * 0.4;
    p.skin.leftLeg.rotation.x = Math.sin(t * 17) * 0.95;
    p.skin.rightLeg.rotation.x = Math.sin(t * 17 + Math.PI) * 0.95;
    p.skin.leftLeg.rotation.z = 0.15 + Math.sin(t * 11) * 0.2;
    p.skin.rightLeg.rotation.z = -0.15 - Math.sin(t * 11) * 0.2;
    p.skin.head.rotation.y = Math.sin(t * 21) * 0.3;
    p.skin.head.rotation.x = -0.1;
    p.skin.body.rotation.z = Math.sin(t * 13) * 0.2;
    p.rotation.z = Math.sin(t * 9) * 0.1;
    squash(p, 1.05 + Math.sin(t * 17) * 0.025);
  },

  // Üzgün: kafa önde, omuzlar düşük; zaman zaman iç çeker, kafasını yavaşça sallar
  sad: (p, t) => {
    const sigh = Math.pow(Math.max(0, Math.sin(t * 0.55)), 3);
    const shake = Math.pow(Math.max(0, Math.sin(t * 0.4 - 1)), 6) * Math.sin(t * 2.6);
    p.skin.head.rotation.x = 0.45 + sigh * 0.1;
    p.skin.head.rotation.y = Math.sin(t * 0.5) * 0.1 + shake * 0.16;
    p.skin.leftArm.rotation.z = 0.02;
    p.skin.rightArm.rotation.z = -0.02;
    p.skin.leftArm.rotation.x = 0.1 - sigh * 0.08;
    p.skin.rightArm.rotation.x = 0.1 - sigh * 0.08;
    p.rotation.z = Math.sin(t * 0.8) * 0.03;
    p.position.y += -0.3 + sigh * 0.1;
    squash(p, 1 - 0.02 * sigh);
  },
};

/** Basit vokselsiz büyüteç: mat arduvaz çerçeve + buz mavisi cam. */
function makeLens(): Group {
  const g = new Group();
  const frame = new MeshLambertMaterial({ color: 0x8a919b });
  const ring = new Mesh(new TorusGeometry(2.1, 0.42, 8, 20), frame);
  const glass = new Mesh(new CircleGeometry(2.0, 20), new MeshBasicMaterial({ color: 0x9fc1dc, transparent: true, opacity: 0.35, side: DoubleSide }));
  const handle = new Mesh(new BoxGeometry(0.8, 3.4, 0.8), new MeshLambertMaterial({ color: 0x5b4a3a }));
  handle.position.y = -3.6;
  ring.add(glass);
  g.add(ring, handle);
  // Sağ elin ucu (kol pivotu omuzda, el ≈ 10 birim aşağıda)
  g.position.set(0, -11.5, -1.5);
  g.rotation.set(Math.PI / 2, 0, 0);
  g.visible = false;
  return g;
}

/** Altın elma: parlak sarı küp + minik yaprak */
function makeApple(): Group {
  const g = new Group();
  const body = new Mesh(new BoxGeometry(3.4, 3.4, 3.4), new MeshLambertMaterial({ color: 0xf2c230, emissive: 0x6b4a00 }));
  const leaf = new Mesh(new BoxGeometry(0.8, 1.1, 0.8), new MeshLambertMaterial({ color: 0x4caf50 }));
  leaf.position.y = 2.2;
  g.add(body, leaf);
  g.position.set(0, -12.2, -0.2);
  g.visible = false;
  return g;
}

/** Zemin gölgesi: ayakların altında yumuşak, yükseldikçe küçülüp solan koyu daire */
function makeShadow(): Mesh {
  const m = new Mesh(
    new CircleGeometry(6.5, 28),
    new MeshBasicMaterial({ color: 0x000000, transparent: true, opacity: 0.26, depthWrite: false }),
  );
  m.rotation.x = -Math.PI / 2;
  m.position.y = -FOOT - 0.3;
  m.renderOrder = -1;
  return m;
}

/**
 * Pozlar arası geçişin yay ayarı: w = doğal frekans (yüksek = hızlı), z = sönüm (1 altı = aşar/yaylanır).
 * Gizlice bakış yavaş, yakalanınca gözleri kapatma hızlı; canlı hareketler hafif aşar.
 */
const SPRING: Partial<Record<AshiMood, [number, number]>> = {
  "sit-cover": [24, 0.85],
  "sit-peek": [5.5, 1],
  run: [30, 1],
  jump: [22, 0.6],
  land: [26, 0.55],
  bonk: [30, 0.75],
  wave: [16, 0.6],
  "sit-wave": [16, 0.6],
  celebrate: [20, 0.6],
  sad: [8, 1],
  sleep: [6, 1],
  eat: [14, 0.8],
  scare: [34, 0.45],
  ouch: [34, 0.45],
  struggle: [24, 0.5],
  held: [18, 0.55],
  think: [10, 0.9],
};
const SPRING_DEFAULT: [number, number] = [14, 0.85];

/** Hangi ruh hallerinde kafa imleci izler (0 = izlemez, 1 = tam) */
const LOOK: Partial<Record<AshiMood, number>> = { idle: 1, sit: 1, eat: 0.25, "sit-wave": 0.6, wave: 0.55, think: 0.3, sad: 0.25 };

const PARTS = (p: PlayerObject) => [p.skin.head, p.skin.body, p.skin.rightArm, p.skin.leftArm, p.skin.rightLeg, p.skin.leftLeg];
const CHANNELS = 6 * 3 + 3 + 3 + 3;

function snapshot(p: PlayerObject, out: Float64Array) {
  let i = 0;
  for (const part of PARTS(p)) {
    out[i++] = part.rotation.x;
    out[i++] = part.rotation.y;
    out[i++] = part.rotation.z;
  }
  out[i++] = p.position.x;
  out[i++] = p.position.y;
  out[i++] = p.position.z;
  out[i++] = p.rotation.x;
  out[i++] = p.rotation.y;
  out[i++] = p.rotation.z;
  out[i++] = p.scale.x;
  out[i++] = p.scale.y;
  out[i++] = p.scale.z;
}

function apply(p: PlayerObject, v: Float64Array) {
  let i = 0;
  for (const part of PARTS(p)) {
    part.rotation.set(v[i], v[i + 1], v[i + 2]);
    i += 3;
  }
  p.position.set(v[i], v[i + 1], v[i + 2]);
  p.rotation.set(v[i + 3], v[i + 4], v[i + 5]);
  p.scale.set(v[i + 6], v[i + 7], v[i + 8]);
}

interface Props {
  mood: AshiMood;
  /** Gövdenin dönük olduğu yön (radyan): 0 = kameraya, +π/2 / −π/2 = yanlara */
  facing?: number;
  width?: number;
  height?: number;
  /** Fareyle çevrilebilsin mi */
  interactive?: boolean;
  /** Oturulan yeri 3B bir çıkıntı (raf) olarak çiz */
  ledge?: boolean;
  /** Dışarıdan sürülen hareket: tutulup savrulurken gövdenin eğimi (rad) */
  motion?: { current: { tilt: number } };
  /** Kamera yakınlığı (tuval büyükse küçült) */
  zoom?: number;
}

export default function Ashi3D({ mood, facing = -0.42, width = 120, height = 150, interactive = false, ledge = false, motion, zoom = 0.88 }: Props) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const viewer = useRef<SkinViewer | null>(null);
  const moodRef = useRef(mood);
  const skin = useAshi((s) => s.skin);
  const reduceMotion = useSettings((s) => s.settings.theme.reduceMotion);

  const facingRef = useRef(facing);
  moodRef.current = mood;
  facingRef.current = facing;

  useEffect(() => {
    if (!canvas.current) return;
    let v: SkinViewer;
    try {
      v = new SkinViewer({ canvas: canvas.current, width, height, pixelRatio: "match-device", fov: 38, zoom });
    } catch {
      return; // WebGL yoksa maskot sessizce gizlenir
    }
    v.controls.enableZoom = false;
    v.controls.enablePan = false;
    v.controls.enableRotate = interactive;
    // ── Gerçek 3D hissi: yönlü ışıklar, kenar (rim) ışığı, öz gölge, hafif yukarıdan bakış ──
    v.globalLight.intensity = 1.25;
    (v.globalLight as AmbientLight).color.set(0xb9c4ff);
    v.cameraLight.intensity = 0.45;
    const sky = new HemisphereLight(0xe3eaff, 0x4a4468, 1.7);
    const key = new DirectionalLight(0xfff3e2, 3.5);
    key.position.set(-30, 96, 58);
    key.castShadow = true;
    key.shadow.mapSize.set(512, 512);
    key.shadow.camera.left = -34;
    key.shadow.camera.right = 34;
    key.shadow.camera.top = 40;
    key.shadow.camera.bottom = -40;
    key.shadow.camera.near = 10;
    key.shadow.camera.far = 220;
    key.shadow.bias = -0.0015;
    key.shadow.normalBias = 0.35;
    key.shadow.radius = 3;
    const rim = new DirectionalLight(0x7fa8ff, 2.4);
    rim.position.set(60, 28, -70);
    const warm = new DirectionalLight(0xffb27a, 0.7);
    warm.position.set(55, -20, 40);
    v.scene.add(sky, key, key.target, rim, warm);
    v.renderer.shadowMap.enabled = true;
    v.renderer.shadowMap.type = PCFSoftShadowMap;
    v.playerObject.traverse((o) => {
      const m = o as Mesh;
      if (!m.isMesh) return;
      m.castShadow = true;
      m.receiveShadow = true;
      const mat = m.material as MeshStandardMaterial;
      if (mat && "roughness" in mat) {
        mat.roughness = 0.62;
        mat.metalness = 0.04;
      }
    });
    // Hafif yukarıdan bakış: model kameraya göre eğilmiş görünür, derinlik artar
    const dist = v.camera.position.length();
    v.camera.position.set(0, dist * 0.2, dist * 0.98);
    v.controls.update();
    v.playerWrapper.rotation.y = facingRef.current; // varsayılan 3/4 bakış — daha sevimli

    const lens = makeLens();
    v.playerObject.skin.rightArm.add(lens);
    // Oturulan yer (köşe maskotu): ahşap yarım blok. Oturunca alttan büyüyerek belirir, kaldırılınca kaybolur.
    const slab = ledge ? makeSlab() : null;
    if (slab) v.playerWrapper.add(slab);
    let slabK = 0;
    let slabV = 0;
    const apple = makeApple();
    v.playerObject.skin.rightArm.add(apple);
    const shadow = makeShadow();
    v.playerWrapper.add(shadow);
    const floor = new Mesh(new PlaneGeometry(90, 90), new ShadowMaterial({ opacity: 0.3 }));
    floor.rotation.x = -Math.PI / 2;
    floor.position.y = -FOOT - 0.25;
    floor.receiveShadow = true;
    v.scene.add(floor);

    // İmleç takibi: kafa, imlecin Ashi'ye göre yönüne bakar (kısa süre hareketsizse merkeze döner)
    const look = { x: 0, y: 0, at: -100 };
    let clock = 0;
    const onMove = (e: PointerEvent) => {
      const c = canvas.current;
      if (!c) return;
      const r = c.getBoundingClientRect();
      look.x = clamp((e.clientX - (r.left + r.width / 2)) / 320, -1, 1);
      look.y = clamp((e.clientY - (r.top + r.height * 0.3)) / 260, -1, 1);
      look.at = clock;
    };
    window.addEventListener("pointermove", onMove, { passive: true });

    // Tıklayınca tepki: küçük sıçrayış + selam
    let reactAt = -100;
    let reactPending = false;
    const onClick = () => {
      if (!interactive) reactPending = true;
    };
    canvas.current.addEventListener("click", onClick);
    canvas.current.style.cursor = interactive ? "grab" : "pointer";

    const cur = new Float64Array(CHANNELS);
    const vel = new Float64Array(CHANNELS);
    const tgt = new Float64Array(CHANNELS);
    let primed = false;
    let lastT = 0;
    let curMood: AshiMood = moodRef.current;
    let moodAt = 0;
    let lookY = 0;
    let lookX = 0;

    v.animation = new FunctionAnimation((player, t) => {
      clock = t;
      let dt = t - lastT;
      lastT = t;
      if (!(dt > 0) || dt > 0.1) dt = 1 / 60;

      if (moodRef.current !== curMood) {
        curMood = moodRef.current;
        moodAt = t;
      }
      if (reactPending) {
        reactPending = false;
        reactAt = t;
      }

      reset(player);
      lens.visible = false;
      apple.visible = false;
      POSES[curMood](player, t, { lt: t - moodAt, lens, apple });
      const seated = ledge && SEATED.has(curMood);
      if (seated) {
        seatLegs(player, curMood, t, t - moodAt);
        // Ezilme-uzama basamağa göre: ayaklar değil kalça yerinde kalır
        player.position.y -= (FOOT + SEAT_Y) * (player.scale.y - 1);
        if (curMood === "sit") {
          // Canlılık: gövde yavaşça sallanır, eller kenarı iter, kafa hafifçe sağa sola eğilir
          player.skin.body.rotation.z += Math.sin(t * 0.8) * 0.035;
          player.skin.head.rotation.z += Math.sin(t * 0.8 + 0.6) * 0.05;
          player.skin.leftArm.rotation.x += Math.sin(t * 2.1) * 0.08;
          player.skin.rightArm.rotation.x += Math.sin(t * 2.1 + 1.7) * 0.08;
          player.position.y += Math.abs(Math.sin(t * 1.05)) * 0.18;
        }
      }

      // Tutulup savrulurken: sarkaç gibi sağa sola yatar (kafa tutuş noktasında kalır)
      if (motion && (curMood === "held" || curMood === "struggle" || curMood === "ouch")) {
        const th = motion.current.tilt;
        player.rotation.z += th;
        player.position.x += Math.sin(th) * 14;
        player.position.y += 3 * (1 - Math.cos(th)) * 14;
      }

      // İmleci izleme (poz sonrası, kafaya eklenir)
      const gain = LOOK[curMood] ?? 0;
      const idleFor = t - look.at;
      const wantY = gain * look.x * 0.55 * (idleFor > 5 ? 0 : 1);
      const wantX = gain * look.y * 0.28 * (idleFor > 5 ? 0 : 1);
      lookY += (wantY - lookY) * Math.min(1, dt * 7);
      lookX += (wantX - lookX) * Math.min(1, dt * 7);
      player.skin.head.rotation.y += lookY;
      player.skin.head.rotation.x += lookX;

      // Tıklama tepkisi: kol kalkıp sallanır, sıçrar, kafa yana yatar
      const ru = (t - reactAt) / 1.1;
      if (ru >= 0 && ru < 1) {
        const e = Math.sin(ru * Math.PI);
        waveArm(player, t, e);
        player.position.y += 4 * ru * (1 - ru) * 1.3;
        player.skin.head.rotation.z += 0.12 * e;
        squash(player, 1 + 0.04 * e);
      }

      // Hedef poza yay-sönümleyiciyle yaklaş (kare hızından bağımsız)
      snapshot(player, tgt);
      if (!primed) {
        cur.set(tgt);
        vel.fill(0);
        primed = true;
      } else {
        const [w, z] = SPRING[curMood] ?? SPRING_DEFAULT;
        const steps = Math.max(1, Math.ceil(dt / (1 / 120)));
        const h = dt / steps;
        for (let s = 0; s < steps; s++) {
          for (let i = 0; i < CHANNELS; i++) {
            vel[i] += (w * w * (tgt[i] - cur[i]) - 2 * z * w * vel[i]) * h;
            cur[i] += vel[i] * h;
          }
        }
      }
      apply(player, cur);

      // Gölge: yükseldikçe küçülür ve solar
      const lift = Math.max(0, player.position.y);
      const sh = 1 / (1 + lift * 0.09);
      const grounded = !ledge && !curMood.startsWith("sit") && curMood !== "sleep" && curMood !== "eat" && curMood !== "scare";
      shadow.visible = grounded;
      floor.visible = grounded;
      if (slab) {
        // Basamak: oturunca yaylanarak (hafif aşarak) büyür, kalkınca hızla küçülür
        const want = seated ? 1 : 0;
        const [sw, sz] = want ? [19, 0.5] : [32, 1];
        slabV += (sw * sw * (want - slabK) - 2 * sz * sw * slabV) * dt;
        slabK += slabV * dt;
        if (!want && slabK < 0.02) slabK = slabV = 0;
        const k = Math.max(0, slabK);
        slab.visible = k > 0.02;
        slab.scale.set(0.7 + 0.3 * Math.min(1.15, k), k, 0.7 + 0.3 * Math.min(1.15, k));
      }
      shadow.scale.set(sh, sh, sh);
      (shadow.material as MeshBasicMaterial).opacity = 0.26 * sh;

      const w = v.playerWrapper.rotation;
      w.y += (facingRef.current - w.y) * Math.min(1, dt * 11);
    });
    viewer.current = v;
    const el = canvas.current;
    // Oyun açıkken ya da pencere gizliyken WebGL döngüsü durur (ilk kareler çizildikten sonra)
    let restId = requestAnimationFrame(() => {
      restId = requestAnimationFrame(() => {
        v.renderPaused = resting();
      });
    });
    const offRest = onRestChange((r) => {
      v.renderPaused = r;
    });
    return () => {
      cancelAnimationFrame(restId);
      offRest();
      window.removeEventListener("pointermove", onMove);
      el.removeEventListener("click", onClick);
      v.dispose();
      viewer.current = null;
    };
  }, [width, height, interactive, ledge, zoom]);

  useEffect(() => {
    const v = viewer.current;
    if (!v) return;
    void v.loadSkin(skin.dataUrl, { model: skin.slim ? "slim" : "default" });
  }, [skin, width, height, interactive, ledge, zoom]);

  useEffect(() => {
    if (viewer.current?.animation) viewer.current.animation.paused = reduceMotion;
  }, [reduceMotion]);

  return <canvas ref={canvas} className="ashi-canvas" style={{ width, height }} aria-label={tx("Ashi")} />;
}
