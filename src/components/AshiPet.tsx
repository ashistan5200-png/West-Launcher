import { useCallback, useEffect, useRef, useState } from "react";
import { useLocation } from "react-router-dom";
import { AshiAvatar } from "./AshiAvatar";
import type { AshiMood } from "@/lib/ashi";
import { usePet, type Perch } from "@/stores/pet";
import { useOnboarding } from "@/stores/onboarding";
import { tx } from "@/lib/i18n";
import { petSfx } from "@/lib/petSfx";
import { resting } from "@/lib/rest";

/**
 * Kenar maskotu: Ashi varsayılan olarak sol altta, Ayarlar'ın üstündeki çizgide oturur.
 * Fareyle tutulup üst kenarı olan öğelerin (kartlar, menü düğmeleri) üstüne bırakılabilir.
 * Boştayken etrafa bakar, imleci izler, ara sıra altın elma yer ya da kol sallar;
 * 30 sn hiçbir şey yapılmazsa uyur.
 */

const W = 104;
const H = 130;
/** Tuval figürden büyük: savrulurken, zıplarken, kol çırparken hiçbir yeri kesilmez */
const CW = 270;
const CH = 300;
const ZOOM = (0.88 * H) / CH;
/** Kenar çizgisinin figür kutusundaki yeri (üstten oran): ahşap basamağın alt kenarı buraya oturur (Ashi3D geometrisi) */
const SEAT = 0.835;
const SLEEP_AFTER = 30_000;
const FACE_FRONT = -0.42;

/** Bir şeyin üstüne oturulabilen öğeler (Oyna şeridi hariç: Ashi asıl düğmeyi kapatmasın) */
const PERCH_SEL = ".ux-nav, .ux-card, .hm-card, .card, [data-perch]";
const HOME_SEL = ".ux-side-bottom";

const OUCH_LINES = ["Ah!", "Auu!", "Kafam!"];
const HOLD_LINES = ["Bırak beni!", "Yeter ama!", "İndir beni!", "Bıraaak!"];

const LINES = [
  "Merhaba!",
  "Beni istediğin kenara oturtabilirsin.",
  "Bir altın elma fena olmazdı.",
  "Oyna'ya basmayı unutma!",
  "Buradan manzara güzel.",
];

interface Spot {
  x: number;
  y: number;
  visible: boolean;
}

function perchEl(p: Perch): HTMLElement | null {
  return (document.querySelectorAll<HTMLElement>(p.sel)[p.idx] as HTMLElement | undefined) ?? null;
}

function spotOf(el: HTMLElement | null, fx: number): Spot | null {
  if (!el || !el.isConnected) return null;
  const r = el.getBoundingClientRect();
  if (r.width < 24) return null;
  const x = r.left + Math.min(0.92, Math.max(0.08, fx)) * r.width;
  const visible = r.top >= 38 && r.top <= window.innerHeight - 6 && r.bottom > 0;
  return { x, y: r.top, visible };
}

function homeSpot(): Spot {
  const el = document.querySelector<HTMLElement>(HOME_SEL);
  const s = spotOf(el, 0.74);
  if (s) return { ...s, visible: true };
  return { x: 60, y: window.innerHeight - 56, visible: true };
}

/** Sürüklerken, imlece en yakın kenarı bul (sel/idx/fx) — yoksa null */
function nearestPerch(px: number, py: number, maxDist = 80): { perch: Perch; spot: Spot } | null {
  let best: { perch: Perch; spot: Spot; d: number } | null = null;
  const els = document.querySelectorAll<HTMLElement>(PERCH_SEL);
  els.forEach((el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 40 || r.top < 38 || r.top > window.innerHeight - 6) return;
    // Aynı öğe birden fazla seçiciyle eşleşebilir; ilk eşleşen seçiciyi kullan
    const dx = px < r.left ? r.left - px : px > r.right ? px - r.right : 0;
    const dy = Math.abs(py - r.top);
    // Kartların üstü, menü düğmelerinden tercih edilir
    const d = Math.hypot(dx, dy) * (el.matches(".ux-nav") ? 1 : 0.75);
    if (d > maxDist || (best && d >= best.d)) return;
    const sel = ["[data-perch]", ".ux-nav", ".ux-card", ".hm-card", ".card"].find((s) => el.matches(s));
    if (!sel) return;
    const idx = Array.from(document.querySelectorAll(sel)).indexOf(el);
    if (idx < 0) return;
    const fx = Math.min(0.92, Math.max(0.08, (px - r.left) / r.width));
    best = { perch: { sel, idx, fx }, spot: { x: r.left + fx * r.width, y: r.top, visible: true }, d };
  });
  const b = best as { perch: Perch; spot: Spot } | null;
  return b ? { perch: b.perch, spot: b.spot } : null;
}

/** Sürüklerken imlece yakın (≈240 px) kenarlar: temiz, az sayıda ipucu */
function edges(px: number, py: number): { left: number; top: number; width: number }[] {
  const out: { left: number; top: number; width: number; d: number }[] = [];
  document.querySelectorAll<HTMLElement>(PERCH_SEL).forEach((el) => {
    const r = el.getBoundingClientRect();
    if (r.width < 40 || r.top < 38 || r.top > window.innerHeight - 6) return;
    const dx = px < r.left ? r.left - px : px > r.right ? px - r.right : 0;
    const d = Math.hypot(dx, py - r.top);
    if (d < 240) out.push({ left: r.left, top: r.top, width: r.width, d });
  });
  return out.sort((a, b) => a.d - b.d).slice(0, 4);
}

type Mode = "perched" | "drag" | "fly" | "throw";

export function AshiPet() {
  const enabled = usePet((s) => s.enabled);
  const setupOpen = useOnboarding((s) => s.setupOpen);
  const touring = useOnboarding((s) => s.touring);
  if (!enabled || setupOpen || touring) return null;
  return <Pet />;
}

function Pet() {
  const location = useLocation();
  const box = useRef<HTMLDivElement>(null);
  const bubbleEl = useRef<HTMLDivElement>(null);
  const hintBox = useRef<HTMLDivElement>(null);
  const mode = useRef<Mode>("perched");
  const pos = useRef<{ x: number; y: number } | null>(null);
  const perchEls = useRef<{ el: HTMLElement | null; key: string }>({ el: null, key: "" });
  const fly = useRef<{ sx: number; sy: number; t0: number; d: number; arc: number } | null>(null);
  const drag = useRef<{ gx: number; gy: number; sx: number; sy: number; moved: boolean; t0: number; cand: { perch: Perch; spot: Spot } | null } | null>(null);
  const pointer = useRef({ x: -999, y: -999 });
  const lastInput = useRef(Date.now());
  const busyUntil = useRef(0);
  const lostSince = useRef(0);
  const motion = useRef({ tilt: 0 });
  const phys = useRef({ tiltV: 0, rvx: 0, rvy: 0, px: 0, py: 0, vx: 0, vy: 0, t0: 0, lastHit: 0, recoilX: 0, recoilY: 0, last: 0 });
  const holdIds = useRef<number[]>([]);
  const struggling = useRef(false);

  const [mood, setMood] = useState<AshiMood>("sit");
  const [dragging, setDragging] = useState(false);
  const [bubble, setBubble] = useState<string | null>(null);
  const [hint, setHint] = useState<{ edges: { left: number; top: number; width: number }[]; best: { x: number; y: number } | null }>({ edges: [], best: null });
  const asleep = useRef(false);
  const moodRef = useRef<AshiMood>("sit");
  const timers = useRef<number[]>([]);

  const set = useCallback((m: AshiMood) => {
    moodRef.current = m;
    setMood(m);
  }, []);
  const later = useCallback((fn: () => void, ms: number) => {
    const id = window.setTimeout(fn, ms);
    timers.current.push(id);
    return id;
  }, []);
  const say = useCallback((s: string, ms = 2800) => {
    setBubble(s);
    later(() => setBubble((b) => (b === s ? null : b)), ms);
  }, [later]);

  const target = useCallback((): Spot => {
    const p = usePet.getState().perch;
    if (p) {
      const key = `${p.sel}#${p.idx}`;
      let el = perchEls.current.key === key && perchEls.current.el?.isConnected ? perchEls.current.el : null;
      if (!el) {
        el = perchEl(p);
        perchEls.current = { el, key };
      }
      const s = spotOf(el, p.fx);
      if (s) {
        lostSince.current = 0;
        return s;
      }
      // Kenar yok (sayfa değişti): bir süre bekle, sonra eve dön
      if (!lostSince.current) lostSince.current = Date.now();
      if (Date.now() - lostSince.current > 900) {
        usePet.getState().setPerch(null);
        lostSince.current = 0;
      }
      return { ...(pos.current ?? homeSpot()), visible: false };
    }
    return homeSpot();
  }, []);

  const bounds = () => ({
    minX: W / 2 + 2,
    maxX: window.innerWidth - W / 2 - 2,
    minY: 40 + H * SEAT,
    maxY: window.innerHeight - H * (1 - SEAT) - 2,
  });
  const dragMood = (): AshiMood => (struggling.current ? "struggle" : "held");

  /** Duvara çarpma: "ah!", kafasını tutar */
  const ouch = useCallback((speed: number, nx: number, ny: number) => {
    const now = performance.now();
    if (now - phys.current.lastHit < 900 || speed < 230) return;
    phys.current.lastHit = now;
    phys.current.recoilX = nx * Math.min(14, speed / 60);
    phys.current.recoilY = ny * Math.min(14, speed / 60);
    petSfx.ouch();
    set("ouch");
    say(tx(OUCH_LINES[Math.floor(Math.random() * OUCH_LINES.length)]), 1300);
    later(() => {
      if (moodRef.current === "ouch") set(mode.current === "drag" ? dragMood() : "held");
    }, 1100);
  }, [set, say, later]);

  const clearHold = useCallback(() => {
    holdIds.current.forEach((i) => {
      window.clearTimeout(i);
      window.clearInterval(i);
    });
    holdIds.current = [];
    struggling.current = false;
  }, []);

  /** Hedefe zıplayarak git (uçuş), sonra in */
  const flyTo = useCallback(() => {
    const cur = pos.current ?? homeSpot();
    const tg = target();
    const dist = Math.hypot(tg.x - cur.x, tg.y - cur.y);
    fly.current = { sx: cur.x, sy: cur.y, t0: performance.now(), d: Math.min(0.95, 0.42 + dist / 1500), arc: Math.min(150, Math.max(36, dist * 0.28)) };
    mode.current = "fly";
    asleep.current = false;
    clearHold();
    petSfx.hop();
    set("jump");
  }, [set, target, clearHold]);

  // Her kare konumu uygula
  useEffect(() => {
    let raf = 0;
    const frame = (now: number) => {
      raf = requestAnimationFrame(frame);
      const el = box.current;
      // Oyun açıkken Ashi yerinde durur; konum hesabı da beklesin
      if (!el || (mode.current === "perched" && resting())) return;
      const tg = target();
      if (!pos.current) pos.current = { x: tg.x, y: tg.y };
      let visible = tg.visible;
      if (mode.current === "perched") {
        pos.current.x = tg.x;
        pos.current.y = tg.y;
      } else if (mode.current === "fly" && fly.current) {
        const f = fly.current;
        const u = Math.min(1, (now - f.t0) / 1000 / f.d);
        const e = u * u * (3 - 2 * u);
        pos.current.x = f.sx + (tg.x - f.sx) * e;
        pos.current.y = f.sy + (tg.y - f.sy) * e - f.arc * 4 * u * (1 - u);
        visible = true;
        if (u >= 1) {
          mode.current = "perched";
          fly.current = null;
          pos.current.x = tg.x;
          pos.current.y = tg.y;
          set("land");
          petSfx.land();
          later(() => {
            if (moodRef.current === "land") set("sit");
          }, 260);
        }
      } else if (mode.current === "drag" && drag.current) {
        visible = true;
        const bd = bounds();
        const ph = phys.current;
        const dt = Math.min(0.05, Math.max(0.001, (now - (ph.last || now)) / 1000));
        const rx = pointer.current.x - drag.current.gx;
        const ry = pointer.current.y - drag.current.gy;
        ph.rvx += ((rx - ph.px) / dt - ph.rvx) * 0.3;
        ph.rvy += ((ry - ph.py) / dt - ph.rvy) * 0.3;
        ph.px = rx;
        ph.py = ry;
        const cx = Math.min(bd.maxX, Math.max(bd.minX, rx));
        const cy = Math.min(bd.maxY, Math.max(bd.minY, ry));
        // Duvara çarpma: içeri doğru hızlı itildiyse
        if (rx < bd.minX) ouch(Math.abs(ph.rvx), 1, 0);
        else if (rx > bd.maxX) ouch(Math.abs(ph.rvx), -1, 0);
        if (ry < bd.minY) ouch(Math.abs(ph.rvy), 0, 1);
        else if (ry > bd.maxY) ouch(Math.abs(ph.rvy), 0, -1);
        pos.current.x = cx + ph.recoilX;
        pos.current.y = cy + ph.recoilY;
      } else if (mode.current === "throw") {
        visible = true;
        const bd = bounds();
        const ph = phys.current;
        const dt = Math.min(0.033, Math.max(0.001, (now - (ph.last || now)) / 1000));
        ph.vy += 2300 * dt;
        pos.current.x += ph.vx * dt;
        pos.current.y += ph.vy * dt;
        if (pos.current.x < bd.minX) {
          pos.current.x = bd.minX;
          ouch(Math.abs(ph.vx), 1, 0);
          ph.vx = Math.abs(ph.vx) * 0.5;
        } else if (pos.current.x > bd.maxX) {
          pos.current.x = bd.maxX;
          ouch(Math.abs(ph.vx), -1, 0);
          ph.vx = -Math.abs(ph.vx) * 0.5;
        }
        if (pos.current.y < bd.minY) {
          pos.current.y = bd.minY;
          ouch(Math.abs(ph.vy), 0, 1);
          ph.vy = Math.abs(ph.vy) * 0.5;
        }
        let rest = false;
        if (pos.current.y > bd.maxY) {
          pos.current.y = bd.maxY;
          if (ph.vy > 380) ouch(ph.vy, 0, -1);
          ph.vy = -ph.vy * 0.4;
          ph.vx *= 0.8;
          rest = Math.abs(ph.vy) < 160;
        }
        if (rest || now - ph.t0 > 1800) {
          // Dinlen: en yakın kenara zıplayarak git (kart > menü)
          const c = nearestPerch(pos.current.x, pos.current.y, 99999);
          usePet.getState().setPerch(c ? c.perch : null);
          perchEls.current = { el: null, key: "" };
          setHint({ edges: [], best: null });
          flyTo();
        }
      }
      // Recoil sönümü, sarkaç eğimi
      {
        const ph = phys.current;
        const dt = Math.min(0.05, Math.max(0.001, (now - (ph.last || now)) / 1000));
        ph.last = now;
        ph.recoilX *= Math.exp(-dt * 11);
        ph.recoilY *= Math.exp(-dt * 11);
        const swinging = mode.current === "drag" || mode.current === "throw";
        const vxs = mode.current === "throw" ? ph.vx : ph.rvx;
        const targetTilt = swinging ? Math.max(-0.6, Math.min(0.6, -vxs * 0.0012)) : 0;
        ph.tiltV += (80 * (targetTilt - motion.current.tilt) - 7 * ph.tiltV) * dt;
        motion.current.tilt += ph.tiltV * dt;
        if (!swinging && Math.abs(motion.current.tilt) < 0.002 && Math.abs(ph.tiltV) < 0.01) motion.current.tilt = 0;
      }
      const x = Math.round(pos.current.x - CW / 2);
      const y = Math.round(pos.current.y - (CH / 2 + (SEAT - 0.5) * H));
      el.style.transform = `translate3d(${x}px, ${y}px, 0)`;
      el.style.opacity = visible ? "1" : "0";
      el.style.visibility = visible ? "visible" : "hidden";
      // Konuşma balonu pozisyonu
      const b = bubbleEl.current;
      if (b) b.style.transform = `translate3d(${Math.round(Math.min(window.innerWidth - 100, Math.max(100, pos.current.x)))}px, ${Math.round(pos.current.y - H * SEAT - 6)}px, 0) translate(-50%, -100%)`;
    };
    raf = requestAnimationFrame(frame);
    return () => cancelAnimationFrame(raf);
  }, [target, set, later, ouch, flyTo]);

  // Sayfa değişince hedefi yeniden çöz
  useEffect(() => {
    perchEls.current = { el: null, key: "" };
    lostSince.current = 0;
  }, [location.pathname]);

  // Kullanıcı hareketi: uyku sayacını sıfırlar (uyuyan Ashi'yi yalnızca tıklamak uyandırır)
  useEffect(() => {
    const seen = () => {
      if (!asleep.current) lastInput.current = Date.now();
    };
    const move = (e: PointerEvent) => {
      pointer.current = { x: e.clientX, y: e.clientY };
      seen();
    };
    window.addEventListener("pointermove", move, { passive: true });
    window.addEventListener("pointerdown", seen, { passive: true });
    window.addEventListener("keydown", seen);
    window.addEventListener("wheel", seen, { passive: true });
    return () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerdown", seen);
      window.removeEventListener("keydown", seen);
      window.removeEventListener("wheel", seen);
    };
  }, []);

  /** Uyuyan Ashi'yi uyandır: irkilir, sonra toparlanır */
  const startle = useCallback(() => {
    asleep.current = false;
    lastInput.current = Date.now();
    busyUntil.current = Date.now() + 2200;
    set("scare");
    petSfx.scare();
    say(tx("Aaah!"), 1100);
    later(() => {
      if (moodRef.current === "scare") {
        set("sit");
        say(tx("Ödümü patlattın!"), 2200);
      }
    }, 1400);
  }, [set, say, later]);

  // Boştayken rastgele olaylar + uyku
  useEffect(() => {
    const id = window.setInterval(() => {
      if (mode.current !== "perched" || document.hidden) return;
      const now = Date.now();
      if (now < busyUntil.current) return;
      const m = moodRef.current;
      if (m !== "sit") return;
      if (now - lastInput.current > SLEEP_AFTER) {
        asleep.current = true;
        set("sleep");
        petSfx.yawn();
        return;
      }
    }, 1000);
    let ev = 0;
    const schedule = () => {
      ev = window.setTimeout(() => {
        schedule();
        if (mode.current !== "perched" || document.hidden || asleep.current) return;
        if (Date.now() < busyUntil.current || moodRef.current !== "sit") return;
        const r = Math.random();
        if (r < 0.4) {
          busyUntil.current = Date.now() + 4200;
          set("eat");
          [850, 1800, 2750].forEach((ms) => later(() => moodRef.current === "eat" && petSfx.munch(), ms));
          later(() => {
            if (moodRef.current === "eat") {
              set("sit-wave");
              petSfx.yum();
              say(tx("Altın elma bitti!"), 1800);
              later(() => moodRef.current === "sit-wave" && set("sit"), 1500);
            }
          }, 3700);
        } else if (r < 0.75) {
          busyUntil.current = Date.now() + 2600;
          set("sit-wave");
          petSfx.hello();
          later(() => moodRef.current === "sit-wave" && set("sit"), 2400);
        } else {
          say(tx(LINES[Math.floor(Math.random() * LINES.length)]), 2600);
        }
      }, 9000 + Math.random() * 12000);
    };
    schedule();
    return () => {
      window.clearInterval(id);
      window.clearTimeout(ev);
    };
  }, [set, say, later]);

  useEffect(() => () => timers.current.forEach((t) => window.clearTimeout(t)), []);

  // ── Sürükle-bırak ──
  const onDown = (e: React.PointerEvent) => {
    if (e.button !== 0 || mode.current === "fly" || !pos.current) return;
    (e.currentTarget as HTMLElement).setPointerCapture(e.pointerId);
    pointer.current = { x: e.clientX, y: e.clientY };
    drag.current = { gx: e.clientX - pos.current.x, gy: e.clientY - pos.current.y, sx: e.clientX, sy: e.clientY, moved: false, t0: Date.now(), cand: null };
  };
  const onMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    pointer.current = { x: e.clientX, y: e.clientY };
    if (!d.moved && Math.hypot(e.clientX - d.sx, e.clientY - d.sy) > 5) {
      d.moved = true;
      mode.current = "drag";
      asleep.current = false;
      petSfx.pickup();
      busyUntil.current = Date.now() + 1e9;
      setDragging(true);
      set("held");
      setBubble(null);
      const ph = phys.current;
      ph.rvx = 0;
      ph.rvy = 0;
      ph.px = pointer.current.x - d.gx;
      ph.py = pointer.current.y - d.gy;
      ph.last = performance.now();
      clearHold();
      // Uzun süre tutulursa: debelenir, "bırak beni!"
      holdIds.current.push(
        window.setTimeout(() => {
          if (mode.current !== "drag") return;
          struggling.current = true;
          if (moodRef.current === "held") set("struggle");
          petSfx.struggle();
          say(tx(HOLD_LINES[0]), 1800);
          holdIds.current.push(
            window.setInterval(() => {
              if (mode.current !== "drag") return;
              petSfx.struggle();
              say(tx(HOLD_LINES[Math.floor(Math.random() * HOLD_LINES.length)]), 1600);
            }, 2600),
          );
        }, 3500),
      );
    }
    if (d.moved) {
      // Seçili nokta: Ashi'nin oturacağı yer (imleç + ofset) üzerinden en yakın kenar
      const c = nearestPerch(e.clientX, e.clientY + 8);
      d.cand = c;
      setHint({ edges: edges(e.clientX, e.clientY), best: c ? { x: c.spot.x, y: c.spot.y } : null });
    }
  };
  const onUp = (e: React.PointerEvent) => {
    const d = drag.current;
    drag.current = null;
    if (!d) return;
    try {
      (e.currentTarget as HTMLElement).releasePointerCapture(e.pointerId);
    } catch {
      /* yok say */
    }
    if (!d.moved) {
      if (mode.current === "perched" && asleep.current) {
        startle();
        return;
      }
      // Tıklama: kol sallar + söz söyler
      if (mode.current === "perched") {
        busyUntil.current = Date.now() + 1800;
        const dbl = Date.now() - lastClick.current < 380;
        lastClick.current = Date.now();
        if (dbl) {
          set("sit-wave");
          petSfx.hello();
          say(tx("Yaşasın!"), 1500);
          later(() => moodRef.current === "sit-wave" && set("sit"), 1800);
        } else {
          set("sit-wave");
          petSfx.hello();
          say(tx(LINES[Math.floor(Math.random() * LINES.length)]), 2400);
          later(() => moodRef.current === "sit-wave" && set("sit"), 1600);
        }
      }
      return;
    }
    setDragging(false);
    clearHold();
    const ph = phys.current;
    const speed = Math.hypot(ph.rvx, ph.rvy);
    if (speed > 750) {
      // Fırlat: duvarlardan seker, çarpınca "ah!" der
      ph.vx = Math.max(-2200, Math.min(2200, ph.rvx));
      ph.vy = Math.max(-2200, Math.min(2200, ph.rvy));
      ph.t0 = performance.now();
      mode.current = "throw";
      busyUntil.current = Date.now() + 1e9;
      set("held");
      return;
    }
    setHint({ edges: [], best: null });
    busyUntil.current = Date.now() + 700;
    usePet.getState().setPerch(d.cand ? d.cand.perch : null);
    perchEls.current = { el: null, key: "" };
    flyTo();
  };
  const lastClick = useRef(0);
  const lastHover = useRef(0);
  /** Fare üstüne gelince Ashi selam verir (9 sn'de bir) */
  const onEnter = () => {
    const now = Date.now();
    if (mode.current !== "perched" || asleep.current || moodRef.current !== "sit" || now - lastHover.current < 9000 || now < busyUntil.current) return;
    lastHover.current = now;
    busyUntil.current = now + 1800;
    set("sit-wave");
    petSfx.hello();
    later(() => moodRef.current === "sit-wave" && set("sit"), 1700);
  };

  return (
    <>
      {dragging && (
        <div className="ashi-pet-hints" aria-hidden ref={hintBox}>
          {hint.edges.map((e, i) => (
            <span key={i} className="ashi-pet-edge" style={{ left: e.left, top: e.top, width: e.width }} />
          ))}
          {hint.best && <span className="ashi-pet-edge best" style={{ left: hint.best.x - 40, top: hint.best.y, width: 80 }} />}
        </div>
      )}
      <div ref={bubbleEl} className="ashi-pet-bubble" style={{ opacity: bubble ? 1 : 0 }} aria-live="polite">
        {bubble}
      </div>
      <div ref={box} className="ashi-pet" style={{ width: CW, height: CH }}>
        <AshiAvatar mood={mood} facing={FACE_FRONT} width={CW} height={CH} zoom={ZOOM} ledge motion={motion} />
        {mood === "sleep" && (
          <span className="ashi-zzz" aria-hidden style={{ left: CW / 2 + 16, top: CH / 2 - 92, right: "auto" }}>
            <i>z</i>
            <i>z</i>
            <i>Z</i>
          </span>
        )}
        <div
          className="ashi-pet-hit"
          style={{ cursor: dragging ? "grabbing" : "grab", left: CW / 2 - W * 0.36, top: CH / 2 - H * 0.46, width: W * 0.72, height: H * 0.76 }}
          onPointerEnter={onEnter}
          onPointerDown={onDown}
          onPointerMove={onMove}
          onPointerUp={onUp}
          onPointerCancel={onUp}
          role="img"
          aria-label={tx("Ashi")}
        />
      </div>
    </>
  );
}
