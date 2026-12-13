import { usePet } from "@/stores/pet";

/** Ashi'nin küçük sesleri: dosya yok, WebAudio ile anlık üretilir. Düşük ses, kapatılabilir. */
let ctx: AudioContext | null = null;

function ac(): AudioContext | null {
  if (!usePet.getState().sfx) return null;
  try {
    if (!ctx) {
      const C = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
      if (!C) return null;
      ctx = new C();
    }
    if (ctx.state === "suspended") void ctx.resume();
    return ctx;
  } catch {
    return null;
  }
}

interface Tone {
  type?: OscillatorType;
  gain?: number;
  to?: number;
  delay?: number;
}

function tone(freq: number, dur: number, o: Tone = {}) {
  const c = ac();
  if (!c) return;
  const t0 = c.currentTime + (o.delay ?? 0);
  const osc = c.createOscillator();
  const g = c.createGain();
  osc.type = o.type ?? "square";
  osc.frequency.setValueAtTime(freq, t0);
  if (o.to) osc.frequency.exponentialRampToValueAtTime(Math.max(20, o.to), t0 + dur);
  const peak = o.gain ?? 0.05;
  g.gain.setValueAtTime(0.0001, t0);
  g.gain.exponentialRampToValueAtTime(peak, t0 + 0.012);
  g.gain.exponentialRampToValueAtTime(0.0001, t0 + dur);
  osc.connect(g).connect(c.destination);
  osc.start(t0);
  osc.stop(t0 + dur + 0.02);
}

function noise(dur: number, o: { gain?: number; freq?: number; delay?: number } = {}) {
  const c = ac();
  if (!c) return;
  const t0 = c.currentTime + (o.delay ?? 0);
  const n = Math.max(1, Math.floor(c.sampleRate * dur));
  const buf = c.createBuffer(1, n, c.sampleRate);
  const d = buf.getChannelData(0);
  for (let i = 0; i < n; i++) d[i] = (Math.random() * 2 - 1) * (1 - i / n);
  const src = c.createBufferSource();
  src.buffer = buf;
  const f = c.createBiquadFilter();
  f.type = "lowpass";
  f.frequency.value = o.freq ?? 900;
  const g = c.createGain();
  g.gain.value = o.gain ?? 0.07;
  src.connect(f).connect(g).connect(c.destination);
  src.start(t0);
}

export const petSfx = {
  /** Tutulup kaldırılırken: yukarı kayan "pop" */
  pickup: () => tone(380, 0.11, { to: 760, gain: 0.045 }),
  /** Kenara iniş: ahşap basamak yerine oturur — kuru, kısa bir "tak" */
  land: () => {
    tone(190, 0.07, { type: "square", to: 110, gain: 0.03 });
    tone(105, 0.12, { type: "sine", to: 70, gain: 0.09 });
    noise(0.045, { gain: 0.07, freq: 1500 });
  },
  /** Zıplayış */
  hop: () => tone(300, 0.14, { to: 620, gain: 0.04, type: "triangle" }),
  /** Elma ısırığı */
  munch: () => {
    noise(0.07, { gain: 0.09, freq: 1800 });
    noise(0.06, { gain: 0.07, freq: 1400, delay: 0.1 });
  },
  /** Elma bitince mutlu üçlü */
  yum: () => {
    tone(523, 0.09, { gain: 0.04 });
    tone(659, 0.09, { gain: 0.04, delay: 0.09 });
    tone(784, 0.16, { gain: 0.04, delay: 0.18 });
  },
  /** Selam: iki nota cıvıltı */
  hello: () => {
    tone(660, 0.08, { gain: 0.04, type: "triangle" });
    tone(880, 0.12, { gain: 0.04, type: "triangle", delay: 0.08 });
  },
  /** Korkma: ani yüksek çığlık */
  scare: () => {
    tone(900, 0.22, { to: 1900, gain: 0.06, type: "sawtooth" });
    tone(1250, 0.2, { to: 2400, gain: 0.03, type: "square", delay: 0.02 });
    noise(0.1, { gain: 0.04, freq: 3000 });
  },
  /** Duvara çarpma: "ah!" + tok vuruş */
  ouch: () => {
    tone(560, 0.16, { to: 230, gain: 0.07, type: "triangle" });
    tone(420, 0.12, { to: 180, gain: 0.04, type: "square", delay: 0.02 });
    noise(0.07, { gain: 0.08, freq: 400 });
  },
  /** Debelenme: kısa, tiz çırpınma sesleri */
  struggle: () => {
    tone(780, 0.07, { to: 1250, gain: 0.04, type: "square" });
    tone(700, 0.07, { to: 1150, gain: 0.04, type: "square", delay: 0.11 });
    tone(820, 0.08, { to: 1350, gain: 0.04, type: "square", delay: 0.22 });
  },
  /** Uykuya dalış: alçalan esneme */
  yawn: () => tone(420, 0.7, { to: 190, gain: 0.03, type: "sine" }),
};
