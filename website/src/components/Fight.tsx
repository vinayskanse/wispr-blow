import { useEffect, useRef, useState } from "react";
import { APP_NAME, SITE_URL } from "../config";

/* Two stickmen fight. You pick how yours fights, typing or talking, and the computer takes the other.
   Typing: every finished word is a punch, every fourth a kick. Talking: your voice is a punch, a scream is a kick.
   Everything happens in the page; the audio is only measured, never recorded or sent. */

type Mode = "type" | "talk";
type Phase = "pick" | "count" | "fight" | "over";
type Move = "punch" | "kick";

const WORDS = "punch kick slam jab smash bonk whack pow boom crush hit block dodge deadline friday email meeting reply slack draft urgent asap sync invoice".split(" ");
const nextWord = (not: string) => {
  let word = not;
  while (word === not) word = WORDS[Math.floor(Math.random() * WORDS.length)];
  return word;
};

const W = 960, H = 460, FLOOR = 405;
const INK = "#141414", CORAL = "#EF7A5A", TEAL = "#1E4B44";
const CONTACT = 0.36; // how far through a move the blow lands
const LENGTH = { punch: 0.58, kick: 0.72 };

const CPU = {
  talk: { every: [1.0, 1.55], damage: { punch: 6, kick: 9 }, shout: ["AAAAA", "GET HIM", "SAY LESS", "TOO SLOW", "YAAAA"] },
  type: { every: [1.3, 2.0], damage: { punch: 6, kick: 9 }, shout: ["clack", "clack clack", "one sec", "typing…", "teh"] },
};

type Fighter = {
  hp: number; shown: number; ghost: number; move: Move; t: number; landed: boolean; damage: number; loud: boolean;
  hurt: number; hurtV: number; say: string; sayFor: number; trail: { x: number; y: number }[];
};
const fresh = (): Fighter => ({ hp: 100, shown: 100, ghost: 100, move: "punch", t: 1, landed: true, damage: 0, loud: false, hurt: 0, hurtV: 0, say: "", sayFor: 0, trail: [] });
type Spark = { x: number; y: number; vx: number; vy: number; life: number; color: string };
type Pop = { x: number; y: number; text: string; age: number; life: number; size: number };
type Ring = { x: number; y: number; age: number; big: boolean };

const clamp = (v: number) => Math.min(1, Math.max(0, v));
const smooth = (v: number) => { v = clamp(v); return v * v * v * (v * (v * 6 - 15) + 10); };
const snap = (v: number) => 1 - Math.pow(1 - clamp(v), 4);
const mix = (a: number, b: number, k: number) => a + (b - a) * k;

/* A pose is a handful of points, feet at the origin, facing right. */
type Pose = { x: number; hip: [number, number]; neck: [number, number]; head: [number, number]; hand: [number, number]; guard: [number, number]; foot: [number, number]; back: [number, number] };
const IDLE: Pose = { x: 0, hip: [0, -108], neck: [8, -190], head: [16, -231], hand: [66, -196], guard: [42, -172], foot: [48, 0], back: [-48, 0] };
const KEYS: Record<Move, { wind: Pose; hit: Pose }> = {
  punch: {
    wind: { x: -22, hip: [-12, -100], neck: [-26, -180], head: [-28, -220], hand: [-32, -172], guard: [26, -180], foot: [46, 0], back: [-58, 0] },
    hit: { x: 148, hip: [30, -102], neck: [68, -178], head: [86, -214], hand: [208, -184], guard: [56, -148], foot: [94, 0], back: [-62, 0] },
  },
  kick: {
    wind: { x: -12, hip: [-6, -98], neck: [6, -178], head: [14, -218], hand: [58, -188], guard: [28, -170], foot: [30, -72], back: [-42, 0] },
    hit: { x: 112, hip: [6, -124], neck: [-52, -188], head: [-76, -222], hand: [-6, -206], guard: [-104, -148], foot: [190, -178], back: [-18, 0] },
  },
};
const blend = (a: Pose, b: Pose, k: number): Pose => {
  const p = (u: [number, number], v: [number, number]): [number, number] => [mix(u[0], v[0], k), mix(u[1], v[1], k)];
  return { x: mix(a.x, b.x, k), hip: p(a.hip, b.hip), neck: p(a.neck, b.neck), head: p(a.head, b.head), hand: p(a.hand, b.hand), guard: p(a.guard, b.guard), foot: p(a.foot, b.foot), back: p(a.back, b.back) };
};
function poseOf(f: Fighter, time: number): Pose {
  const breathe = Math.sin(time * 3.4);
  const idle: Pose = {
    ...IDLE, hip: [0, -108 + breathe * 4], neck: [8 + breathe * 2, -190 + breathe * 6], head: [16 + breathe * 3, -231 + breathe * 7],
    hand: [66 + Math.sin(time * 3.4 + 1) * 6, -196 + breathe * 9], guard: [42, -172 + Math.sin(time * 3.4 + 2) * 7],
  };
  if (f.t >= 1) return idle;
  const { wind, hit } = KEYS[f.move];
  if (f.t < 0.2) return blend(idle, wind, smooth(f.t / 0.2));
  if (f.t < CONTACT) return blend(wind, hit, snap((f.t - 0.2) / (CONTACT - 0.2)));
  if (f.t < 0.5) return hit;
  return blend(hit, idle, smooth((f.t - 0.5) / 0.5));
}

/* A rubber-hose limb: one curve from root to tip, bowed to one side. It bows less as it straightens. */
function limb(g: CanvasRenderingContext2D, a: [number, number], b: [number, number], length: number, side: number) {
  const dx = b[0] - a[0], dy = b[1] - a[1], d = Math.hypot(dx, dy) || 1;
  const bow = Math.sqrt(Math.max(0, length * length - d * d)) * 0.72 * side + 7 * side;
  g.beginPath();
  g.moveTo(a[0], a[1]);
  g.quadraticCurveTo((a[0] + b[0]) / 2 - (dy / d) * bow, (a[1] + b[1]) / 2 + (dx / d) * bow, b[0], b[1]);
  g.stroke();
}

function stickman(g: CanvasRenderingContext2D, f: Fighter, home: number, face: 1 | -1, color: string, time: number, down: number, voice: number, talks: boolean) {
  const p = poseOf(f, time + (face > 0 ? 0 : 1.7));
  const flinch = f.hurt;
  const k = smooth(down);
  const x = home + face * (p.x - flinch * 46 + k * 50);

  g.fillStyle = "rgba(20,20,20,.07)";
  g.beginPath();
  g.ellipse(x - face * k * 120, FLOOR + 6, 84 + k * 60, 12, 0, 0, 7);
  g.fill();

  if (f.trail.length > 1) {
    g.lineCap = "round";
    for (let i = 1; i < f.trail.length; i++) {
      g.globalAlpha = (i / f.trail.length) * 0.28;
      g.strokeStyle = color;
      g.lineWidth = 6 + i * 3;
      g.beginPath();
      g.moveTo(f.trail[i - 1].x, f.trail[i - 1].y);
      g.lineTo(f.trail[i].x, f.trail[i].y);
      g.stroke();
    }
    g.globalAlpha = 1;
  }

  g.save();
  const hopUp = down ? Math.sin(Math.min(1, down * 1.35) * Math.PI) * 120 + Math.sin(clamp((down - 0.74) / 0.26) * Math.PI) * 26 : 0;
  g.translate(x, FLOOR - hopUp - k * 30);
  g.scale(face, 1);
  g.rotate(-k * 1.5);
  const lean = (pt: [number, number]): [number, number] => [pt[0] - flinch * 0.32 * -pt[1] * 0.55, pt[1]];
  const hip = lean(p.hip), neck = lean(p.neck), head = lean(p.head), hand = lean(p.hand), guard = lean(p.guard);
  const shoulder: [number, number] = [mix(neck[0], hip[0], 0.16), mix(neck[1], hip[1], 0.16)];
  const paint = flinch > 0.75 ? "#8d2f1c" : color;
  g.strokeStyle = g.fillStyle = paint;
  g.lineCap = g.lineJoin = "round";

  g.lineWidth = 11;
  limb(g, hip, p.back, 122, -1);
  limb(g, shoulder, guard, 104, 1);
  g.beginPath();
  g.arc(guard[0], guard[1], 15, 0, 7);
  g.fill();
  g.lineWidth = 13;
  g.beginPath();
  g.moveTo(hip[0], hip[1]);
  g.quadraticCurveTo(mix(hip[0], neck[0], 0.5) - 10, mix(hip[1], neck[1], 0.5), neck[0], neck[1]);
  g.stroke();
  g.lineWidth = 11;
  limb(g, hip, p.foot, f.move === "kick" && f.t < 1 ? 150 : 122, -1);
  for (const foot of [p.back, p.foot]) {
    g.beginPath();
    g.ellipse(foot[0] + 12, foot[1] - 4, 22, 11, foot[1] < -120 ? -0.7 : 0, 0, 7);
    g.fill();
  }
  limb(g, shoulder, hand, 118, 1);
  const punching = f.move === "punch" && f.t > 0.2 && f.t < 0.55;
  g.beginPath();
  g.ellipse(hand[0], hand[1], punching ? 27 : 19, punching ? 21 : 19, 0, 0, 7);
  g.fill();

  g.save();
  g.translate(head[0], head[1]);
  const squash = flinch * 0.22 + voice * 0.08;
  g.scale(1 + squash, 1 - squash);
  g.beginPath();
  g.arc(0, 0, 41, 0, 7);
  g.fillStyle = "#fff";
  g.fill();
  g.lineWidth = 10;
  g.stroke();
  g.fillStyle = paint;
  g.lineWidth = 6;
  if (down || flinch > 0.35) {
    for (const ex of [2, 25]) {
      g.beginPath();
      g.moveTo(ex - 7, -16); g.lineTo(ex + 7, -2);
      g.moveTo(ex - 7, -2); g.lineTo(ex + 7, -16);
      g.stroke();
    }
  } else {
    const blink = (time + (face > 0 ? 0 : 1.3)) % 3.6 < 0.12 ? 0.15 : 1;
    for (const ex of [4, 25]) {
      g.beginPath();
      g.ellipse(ex, -9, 5.5, 6.5 * blink, 0, 0, 7);
      g.fill();
    }
    g.beginPath();
    const angry = f.t < 1 ? 7 : 2;
    g.moveTo(-6, -27 - angry / 2); g.lineTo(11, -25 + angry / 2);
    g.moveTo(21, -25 + angry / 2); g.lineTo(36, -27 - angry / 2);
    g.stroke();
  }
  const open = Math.max(talks ? voice : 0, f.sayFor > 0 && talks ? 0.8 : 0, f.t > 0.15 && f.t < 0.55 ? 0.5 : 0);
  g.beginPath();
  if (open > 0.08 && !down) {
    g.ellipse(15, 16, 8 + open * 9, 4 + open * 15, 0, 0, 7);
    g.fill();
  } else {
    g.moveTo(3, 16);
    g.quadraticCurveTo(15, down ? 6 : 19, 27, 16);
    g.stroke();
  }
  g.restore();
  g.restore();
}

export default function Fight() {
  const [phase, setPhase] = useState<Phase>("pick");
  const [mode, setMode] = useState<Mode>("type");
  const [problem, setProblem] = useState("");
  const [word, setWord] = useState(() => nextWord(""));
  const [typed, setTyped] = useState("");
  const [wrong, setWrong] = useState(0);
  const [won, setWon] = useState(false);
  const [seconds, setSeconds] = useState(0);

  const canvas = useRef<HTMLCanvasElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const section = useRef<HTMLElement>(null);
  const live = useRef({
    phase: "pick" as Phase, mode: "type" as Mode, you: fresh(), foe: fresh(), combo: 0, coolFor: 0,
    sparks: [] as Spark[], pops: [] as Pop[], rings: [] as Ring[], shake: 0, freeze: 0, clock: 0, cpuIn: 1, down: 0,
    voice: 0, noise: 0.015,
  });
  const mic = useRef<{ stream: MediaStream; audio: AudioContext; meter: AnalyserNode } | null>(null);

  const closeMic = () => {
    const m = mic.current;
    mic.current = null;
    if (!m) return;
    m.stream.getTracks().forEach((track) => track.stop());
    void m.audio.close();
  };

  const swing = (byYou: boolean, move: Move, damage: number, loud = false) => {
    const f = byYou ? live.current.you : live.current.foe;
    // A blow that has not landed yet still counts when the next one starts.
    const owed = f.landed ? 0 : f.damage;
    Object.assign(f, { move, t: f.t < 1 ? 0.14 : 0, landed: false, damage: damage + owed, loud, trail: [] });
  };

  const land = (byYou: boolean) => {
    const s = live.current;
    const [from, to] = byYou ? [s.you, s.foe] : [s.foe, s.you];
    from.landed = true;
    to.hp = Math.max(0, to.hp - from.damage);
    to.hurtV = from.move === "kick" ? 13 : 9;
    const big = from.move === "kick" || from.loud;
    s.shake = big ? 24 : 12;
    s.freeze = big ? 0.075 : 0.04;
    const x = byYou ? 625 : 335, y = from.move === "kick" ? 228 : 220;
    s.rings.push({ x, y, age: 0, big });
    for (let i = 0; i < (big ? 26 : 14); i++)
      s.sparks.push({ x, y, vx: (Math.random() - 0.5) * 900, vy: (Math.random() - 0.75) * 750, life: 0.6, color: [INK, CORAL, TEAL][i % 3] });
    s.pops.push({ x, y: 135, text: from.loud ? `${from.move.toUpperCase()}!!!` : from.move.toUpperCase(), age: 0, life: 0.85, size: big ? 74 : 56 });
    if (to.hp <= 0) {
      s.phase = "over";
      from.landed = to.landed = true;
      s.pops = [{ x: W / 2, y: 215, text: "K.O.", age: 0, life: 1.8, size: 160 }];
      setWon(byYou);
      setSeconds(s.clock);
      setPhase("over");
      closeMic();
    }
  };

  const strike = (move: Move, loud = false) => {
    if (live.current.phase === "fight") swing(true, move, move === "kick" ? 12 : loud ? 6 : 8, loud);
  };

  const start = async (chosen: Mode) => {
    setProblem("");
    closeMic();
    if (chosen === "talk") {
      try {
        // Left raw: noise suppression and auto gain would flatten a scream.
        const stream = await navigator.mediaDevices.getUserMedia({ audio: { echoCancellation: false, noiseSuppression: false, autoGainControl: false } });
        const audio = new AudioContext();
        const meter = audio.createAnalyser();
        meter.fftSize = 1024;
        audio.createMediaStreamSource(stream).connect(meter);
        mic.current = { stream, audio, meter };
      } catch {
        return setProblem("The microphone is blocked. Allow it in your browser, or type and fight instead.");
      }
    }
    Object.assign(live.current, {
      phase: "count", mode: chosen, you: fresh(), foe: fresh(), sparks: [], pops: [], rings: [],
      shake: 0, freeze: 0, clock: -2.6, cpuIn: 1.3, down: 0, combo: 0, coolFor: 0,
    });
    setMode(chosen);
    setTyped("");
    setWord(nextWord(""));
    setPhase("count");
    section.current?.scrollIntoView({ block: "start" });
  };

  useEffect(() => {
    if (phase === "fight" && mode === "type") input.current?.focus({ preventScroll: true });
  }, [phase, mode]);

  useEffect(() => {
    const el = canvas.current!;
    const g = el.getContext("2d")!;
    const wave = new Float32Array(1024);
    let frame = 0;
    let before = performance.now();

    const draw = (now: number) => {
      frame = requestAnimationFrame(draw);
      const real = Math.min(0.05, (now - before) / 1000);
      before = now;
      const s = live.current;
      s.freeze -= real;
      const dt = s.freeze > 0 ? real * 0.08 : real;
      const time = now / 1000;
      const cpuMode: Mode = s.mode === "type" ? "talk" : "type";

      let loud = 0;
      if (mic.current) {
        mic.current.meter.getFloatTimeDomainData(wave);
        let sum = 0;
        for (const v of wave) sum += v * v;
        loud = Math.sqrt(sum / wave.length);
      }
      s.voice += (Math.min(1, loud * 4) - s.voice) * Math.min(1, real * 18);

      if (s.phase === "count") {
        s.noise = Math.min(0.06, Math.max(s.noise * 0.97, loud));
        s.clock += real;
        if (s.clock >= 0) {
          s.phase = "fight";
          s.clock = 0;
          setPhase("fight");
        }
      } else if (s.phase === "fight") {
        s.clock += real;
        s.coolFor -= real;
        if (s.mode === "talk" && s.coolFor <= 0) {
          if (loud > Math.max(0.2, s.noise * 6)) {
            strike("kick", true);
            s.coolFor = 0.62;
          } else if (loud > Math.max(0.045, s.noise * 2.5)) {
            strike("punch", true);
            s.coolFor = 0.48;
          }
        }
        s.cpuIn -= dt;
        if (s.cpuIn <= 0) {
          const cpu = CPU[cpuMode];
          s.cpuIn = cpu.every[0] + Math.random() * (cpu.every[1] - cpu.every[0]);
          s.foe.say = cpu.shout[Math.floor(Math.random() * cpu.shout.length)];
          s.foe.sayFor = 0.9;
          const move = Math.random() < 0.6 ? "punch" : "kick";
          swing(false, move, cpu.damage[move]);
        }
      } else if (s.phase === "over") {
        s.down = Math.min(1, s.down + real * 0.95);
      }

      for (const [f, byYou] of [[s.you, true], [s.foe, false]] as const) {
        f.t = Math.min(1, f.t + dt / LENGTH[f.move]);
        if (!f.landed && f.t >= CONTACT && s.phase === "fight") land(byYou);
        // The flinch is a damped spring, so a hit wobbles out instead of stopping dead.
        f.hurtV += (-f.hurt * 190 - f.hurtV * 13) * dt;
        f.hurt += f.hurtV * dt;
        f.sayFor -= dt;
        f.shown += (f.hp - f.shown) * Math.min(1, real * 12);
        f.ghost += (f.hp - f.ghost) * Math.min(1, real * 2.5);
        if (f.t > 0.2 && f.t < 0.5 && s.phase === "fight") {
          const p = poseOf(f, time), tip = f.move === "kick" ? p.foot : p.hand, face = byYou ? 1 : -1;
          f.trail.push({ x: (byYou ? 290 : 670) + face * (p.x + tip[0]), y: FLOOR + tip[1] });
          if (f.trail.length > 7) f.trail.shift();
        } else f.trail.shift();
      }
      s.shake *= Math.exp(-real * 9);

      const scale = (el.clientWidth * Math.min(2, window.devicePixelRatio || 1)) / W;
      if (el.width !== Math.round(W * scale) && scale > 0) {
        el.width = Math.round(W * scale);
        el.height = Math.round(H * scale);
      }
      g.setTransform(el.width / W, 0, 0, el.height / H, 0, 0);
      g.fillStyle = "#FBFAF1";
      g.fillRect(0, 0, W, H);
      g.save();
      g.translate((Math.random() - 0.5) * s.shake, (Math.random() - 0.5) * s.shake);
      g.fillStyle = "#E8E4D5";
      g.fillRect(-40, FLOOR + 6, W + 80, 3);

      const youColor = s.mode === "talk" ? CORAL : INK, foeColor = cpuMode === "talk" ? CORAL : INK;
      const youDown = s.phase === "over" && s.you.hp <= 0 ? s.down : 0;
      const foeDown = s.phase === "over" && s.foe.hp <= 0 ? s.down : 0;
      const you = () => stickman(g, s.you, 290, 1, youColor, time, youDown, s.mode === "talk" ? s.voice : 0, s.mode === "talk");
      const foe = () => stickman(g, s.foe, 670, -1, foeColor, time, foeDown, 0, cpuMode === "talk");
      // Whoever is attacking is drawn in front.
      if (s.you.t < s.foe.t) { foe(); you(); } else { you(); foe(); }

      for (const r of s.rings) {
        r.age += real;
        const k = snap(r.age / 0.4);
        g.globalAlpha = 1 - k;
        g.strokeStyle = CORAL;
        g.lineWidth = 14 * (1 - k) + 1;
        g.beginPath();
        g.arc(r.x, r.y, 20 + k * (r.big ? 150 : 95), 0, 7);
        g.stroke();
      }
      s.rings = s.rings.filter((r) => r.age < 0.4);
      s.sparks = s.sparks.filter((p) => (p.life -= dt) > 0);
      for (const p of s.sparks) {
        p.vy += 1800 * dt;
        p.x += p.vx * dt;
        p.y += p.vy * dt;
        g.globalAlpha = Math.min(1, p.life * 3);
        g.fillStyle = p.color;
        g.beginPath();
        g.arc(p.x, p.y, 2 + p.life * 9, 0, 7);
        g.fill();
      }
      g.globalAlpha = 1;
      g.restore();

      if (s.phase !== "pick") {
        const bar = (f: Fighter, x: number, right: boolean, name: string) => {
          const fill = (value: number, color: string) => {
            const w = (340 * value) / 100;
            if (w < 2) return;
            g.fillStyle = color;
            g.beginPath();
            g.roundRect(right ? x + 340 - w : x, 30, w, 18, 9);
            g.fill();
          };
          fill(100, "#E8E4D5");
          fill(f.ghost, CORAL);
          fill(f.shown, TEAL);
          g.fillStyle = INK;
          g.font = "650 15px 'Inter Variable', sans-serif";
          g.letterSpacing = "1.5px";
          g.textAlign = right ? "right" : "left";
          g.fillText(name, right ? x + 340 : x, 78);
          g.letterSpacing = "0px";
          if (!right || f.sayFor <= 0 || s.phase !== "fight") return;
          g.font = "italic 34px 'Instrument Serif', serif";
          g.globalAlpha = Math.min(1, f.sayFor * 3);
          g.fillText(f.say, x + 340, 122);
          g.globalAlpha = 1;
        };
        bar(s.you, 40, false, s.mode === "type" ? "YOU · TYPING" : "YOU · TALKING");
        bar(s.foe, W - 380, true, cpuMode === "type" ? "CPU · TYPING" : "CPU · TALKING");
      }

      g.textAlign = "center";
      if (s.phase === "count") {
        const left = -s.clock / 0.867, n = Math.min(3, Math.ceil(left));
        g.save();
        g.translate(W / 2, 150);
        const pop = 1 + (1 - snap(n - left)) * 0.35;
        g.scale(pop, pop);
        g.fillStyle = INK;
        g.font = "italic 130px 'Instrument Serif', serif";
        g.fillText(String(n), 0, 40);
        g.restore();
      }
      s.pops = s.pops.filter((p) => (p.age += real) < p.life);
      for (const p of s.pops) {
        g.save();
        g.translate(p.x, p.y - p.age * 34);
        const size = 0.55 + 0.45 * snap(p.age / 0.22);
        g.scale(size, size);
        g.globalAlpha = clamp((p.life - p.age) * 3);
        g.font = `italic ${p.size}px 'Instrument Serif', serif`;
        g.lineWidth = 8;
        g.lineJoin = "round";
        g.strokeStyle = "#fff";
        g.strokeText(p.text, 0, 0);
        g.fillStyle = CORAL;
        g.fillText(p.text, 0, 0);
        g.restore();
      }
    };

    frame = requestAnimationFrame(draw);
    return () => {
      cancelAnimationFrame(frame);
      closeMic();
    };
  }, []);

  const type = (next: string) => {
    if (phase !== "fight" || next.length > typed.length + 2) return;
    const s = live.current;
    const clean = next.toLowerCase();
    if (!word.startsWith(clean)) {
      s.combo = 0;
      return setWrong(wrong + 1);
    }
    if (clean !== word) return setTyped(clean);
    setTyped("");
    setWord(nextWord(word));
    strike(++s.combo % 4 === 0 ? "kick" : "punch");
  };

  const post = `i ${won ? "won" : "lost"} a stickman fight by ${mode === "talk" ? "screaming at my laptop" : "typing"}\n\nif you still don't believe me, try it: talk and fight or type and fight`;

  return (
    <section className="wrap fight" id="fight" ref={section} aria-labelledby="f-title">
      <p className="eyebrow center">Still don’t believe us?</p>
      <h2 id="f-title" className="center">Type and fight. <em>Or talk and fight.</em></h2>
      <div className="ring" onClick={() => input.current?.focus({ preventScroll: true })}>
        <div className="arena">
          <canvas ref={canvas} width={W} height={H} role="img" aria-label="Two stickmen fighting" />
          {phase === "pick" && (
            <div className="ring-card">
              <h3>How does your guy fight?</h3>
              <div className="choices">
                <button type="button" onClick={() => start("type")}>
                  <span aria-hidden="true">⌨️</span>
                  <strong>Type and fight</strong>
                  <small>Every word you type is a punch.</small>
                </button>
                <button type="button" onClick={() => start("talk")}>
                  <span aria-hidden="true">🎙️</span>
                  <strong>Talk and fight</strong>
                  <small>Talk to punch. Scream to kick.</small>
                </button>
              </div>
              <p className="ring-fine">The other guy gets the other one. Your mic is only measured for loudness, nothing is recorded.</p>
              {problem && <p className="problem" role="alert">{problem}</p>}
            </div>
          )}
        </div>
        {phase !== "pick" && (
          <div className="dock" aria-live="polite">
            {phase === "count" && <p className="dock-note">Get ready…</p>}
            {phase === "fight" && (
              <>
                {mode === "type" && (
                  <label className="move now" key={`w${wrong}`} data-wrong={wrong > 0 || undefined}>
                    <span aria-hidden="true"><i>{typed}</i>{word.slice(typed.length)}</span>
                    <input ref={input} aria-label={`Type: ${word}`} value={typed} autoFocus onChange={(e) => type(e.target.value)} onPaste={(e) => e.preventDefault()} autoCapitalize="none" autoComplete="off" autoCorrect="off" spellCheck={false} />
                  </label>
                )}
                {mode === "talk" && <p className="dock-shout">Talk to punch. <em>SCREAM to kick.</em></p>}
              </>
            )}
            {phase === "over" && (
              <>
                <p className="dock-verdict">{won ? (mode === "talk" ? "You screamed. You won." : "Your fingers did it.") : mode === "type" ? "You got out-talked." : "You got out-typed."} <span>{seconds.toFixed(1)} s</span></p>
                <div className="dock-actions">
                  <button type="button" className="button small" onClick={() => start(mode === "type" ? "talk" : "type")}>Now {mode === "type" ? "talk" : "type"} and fight</button>
                  <button type="button" className="ring-link" onClick={() => start(mode)}>Rematch</button>
                  <a className="ring-link" href={`https://x.com/intent/post?text=${encodeURIComponent(post)}&url=${encodeURIComponent(SITE_URL + "/#fight")}`} target="_blank" rel="noopener noreferrer">Post on X</a>
                  <a className="ring-link" href="#download">Get {APP_NAME}</a>
                </div>
              </>
            )}
          </div>
        )}
      </div>
    </section>
  );
}
