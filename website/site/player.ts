import type { Bounds, Motion } from "./roll.js";
import type { Lighting, Settings } from "./stage.js";
import type { Letter } from "./shapes.js";

type Name = keyof typeof scenes;
interface View extends Bounds { by: number; at: number }
interface Update { name: Name; canvas?: OffscreenCanvas; file?: ArrayBuffer; seen: Record<string, View>; room: number; by: number; flies?: number }
import cut from "./art/tag.json" with { type: "json" };
import names from "./art/names.json" with { type: "json" };
import text from "./art/letters.json" with { type: "json" };
import { paper } from "./flower.js";
import { act, part, soft, wake } from "./roll.js";
import { ball, box, cord, joined, turned, word } from "./shapes.js";
import { around, camera, stage } from "./stage.js";
import { still } from "./still.js";

const { cos, exp, floor, hypot, max, min, PI, sin, SQRT1_2 } = Math, level = [0, 0, 0, 1], none = [0, 0, 0], one = [1, 1, 1];
const rgb = (color: string) => [1, 3, 5].map(at => parseInt(color.slice(at, at + 2), 16) / 255), cream = rgb(paper.cream);
const page = { toSun: [-0.75, 1, 0.85], sun: 1, air: 0.5, ground: [0.05, 0.13, 0.3], shade: [0.002, 0.008, 0.024] };
const views: Record<string, View> = {}, turns: Record<string, () => void> = {}, firsts: Record<string, () => void> = {}, film = Promise.withResolvers<ArrayBuffer>();
let fly: (at: number) => void;

async function set(name: Name, canvas: OffscreenCanvas, given: Settings & Lighting) {
  const lost = () => postMessage({ name, lost: true });
  canvas.addEventListener("webglcontextlost", lost);
  const [made] = await Promise.all([stage(canvas, given, () => views[name]), views[name] ?? new Promise<void>(done => { firsts[name] = done; })]);
  if (!made) lost();
  return made && { ...made, ...made.scene(given) };
}
function play(name: Name, given: Omit<Motion, "goal"> & Partial<Pick<Motion, "goal">>) {
  turns[name] = act({ getBoundingClientRect: () => views[name] }, { goal: () => views[name].at, ...given });
  postMessage({ name, ready: true });
}
const swings = (at: number, stiff: number, soft: number) => ({
  at, speed: 0,
  to(aim: number, spent: number) { for (let i = 0; i < 4; i++) { this.speed += ((aim - this.at) * stiff - this.speed * soft) * spent / 4; this.at += this.speed * spent / 4; } return Math.abs(this.speed) + Math.abs(aim - this.at) > 0.002; },
});
function smooth(spots: number[][], fine: number) {
  return spots.flatMap((b, i) => {
    const a = spots[max(0, i - 1)], c = spots[min(spots.length - 1, i + 1)], d = spots[min(spots.length - 1, i + 2)];
    return i + 1 < spots.length ? Array.from({ length: fine }, (_, k) => { const s = k / fine; return b.map((n, j) => n + 0.5 * s * (c[j] - a[j] + s * (2 * a[j] - 5 * n + 4 * c[j] - d[j] + s * (3 * (n - c[j]) + d[j] - a[j])))); }) : [b];
  });
}

const EYE = 7;
function formation(wide: number, high: number): [number, number[][]] {
  if (wide > 1.5 * high) return [min(wide / 8.2, high / 2.5), [[-0.74, 0.12, 0.3], [-0.25, 0, -0.8], [0.25, 0.4, 0.5], [0.75, 0.22, -0.3]]];
  if (wide > 0.7 * high) return [min(wide / 4.4, high / 3.4), [[-0.47, 0, -0.9], [0.47, 0.22, -0.6], [-0.42, 0.72, 0.5], [0.46, 0.96, 0.8]]];
  return [wide / 2.9, [[-0.26, 0, -0.9], [0.27, 0.38, 0.3], [-0.26, 0.77, -0.5], [0.22, 1.15, 0.8]]];
}

const scenes = {
  async drop(canvas: OffscreenCanvas) {
    const [file, made] = await Promise.all([film.promise, set("drop", canvas, { ...page, bounds: [[-13, 0, -7], [13, 7.5, 5]], under: [...rgb("#1a4470"), 1] })]);
    if (!made) return;
    const [frames, rate, first, count, far] = new Int32Array(file, 0, 5), heads = new Int32Array(file, 20, count * 4), wide = new Int16Array(file, 20 + count * 16, far), bends = new Int8Array(file, 20 + count * 16 + far * 2), moves = new Int16Array(bends.length), things: { cube: number; size: number[]; tint: number[]; from: number; at: number }[] = [];
    for (let i = 0, at = 0, speed = 0, next = 0; i < bends.length; i++) { if (i % frames === 0) at = speed = 0; speed += bends[i] === -128 ? wide[next++] : bends[i]; moves[i] = at += speed; }
    const tints = (["red", "green", "yellow", "orange", "sky", "pink"] as const).map(name => rgb(paper[name]));
    for (let i = 0, at = 0; i < count; i++) { const [cube, size, kind, from] = heads.subarray(i * 4, i * 4 + 4); things.push({ cube, size: Array<number>(3).fill(size / 1000), tint: tints[kind], from, at }); at += (cube ? 7 : 3) * frames; }
    for (const letter of word(text, 1.5, 0.09)) made.add(letter, 1, { gloss: 0.25 }).set(0, none, level, one, cream);
    const balls = made.add(ball(), things.filter(one => !one.cube).length, { low: ball(10, 16), gloss: 0.86 }), boxes = made.add(box(5), things.filter(one => one.cube).length, { low: box(1), round: 0.07, gloss: 0.6 });
    function pose(time: number) {
      const now = max(0, min(frames - 1.001, time * rate)), f = floor(now), t = now - f; let a = 0, b = 0;
      for (const one of things) {
        const get = (n: number) => { const i = one.at + n * frames + f; return moves[i] + (moves[i + 1] - moves[i]) * t; }, move = [get(0) / 500, get(1) / 500, get(2) / 500], gone = one.from > now;
        if (!one.cube) { balls.set(a++, move, level, gone ? none : one.size, one.tint); continue; }
        const turn = [3, 4, 5, 6].map(get), far = hypot(...turn);
        boxes.set(b++, move, turn.map(n => n / far), gone ? none : one.size, one.tint);
      }
    }
    const opening = first / rate, start = performance.now(), clock = (now: number) => { const t = 0.35 + (now - start) / 1000, rest = 0.9; return still ? opening : t < opening - rest ? t : opening - rest * exp((opening - rest - t) / rest); };
    play("drop", {
      alive: now => clock(now) < opening - 0.004,
      draw(at, now, scale) {
        const { wide, high } = made.fit(), unit = min(wide * 0.9 / text.width, high / 5.6), to = [0, 1.4, 0], from = around(to, 30, 0, 0.15 + 0.16 * at);
        pose(clock(now) + (frames / rate - opening) * at);
        made.draw(camera({ from, to, pin: [0, 0, 0.75], at: [wide / 2, high - (1.25 + 0.4 * at) * unit - 0.02 * high], unit, wide, high }), scale);
      },
      rest: () => made.refine(),
    });
  },

  async tag(canvas: OffscreenCanvas) {
    const made = await set("tag", canvas, { ...page, sun: 0.88, air: 0.48, toSun: [-0.6, 1, -0.7], fades: [3.2, 5.4, 0.86], suns: 14, airs: 24, bounds: [[-4.4, 0, -5.2], [4.4, 4.6, 5.8]] });
    if (!made) return;
    const LONG = 2.1, HIGH = 2.2, DOWN = -3.7, half = (turn: number) => [sin(turn / 2), cos(turn / 2)], ring = (radius: number, z: number) => Array.from({ length: 42 }, (_, i) => [radius * cos(PI / 2 + 2 * PI * i / 40), radius * sin(PI / 2 + 2 * PI * i / 40), z]);
    const face = (list: Letter[], way: number) => joined(word({ letters: list }, 0.2, 0.04).map(({ spots, ways }) => ({ spots: spots.map((n, i) => i % 3 === 1 ? n : way * (i % 3 ? n + 0.17 : n)), ways: ways.map((n, i) => i % 3 === 1 ? n : way * n) })));
    const parts = ([[word({ letters: cut.plate }, 0.3, 0.08)[0], paper.yellow, 0.55], [face(cut.front, 1), paper.ink, 0.12], [face(cut.back, -1), paper.ink, 0.12], [joined([1, -1].map(side => cord(ring(0.38, side * 0.15), 0.09, 12))), paper.cream, 0.7]] as const).map(([shape, color, gloss]) => [made.add(shape, 1, { gloss }), rgb(color)] as const);
    const top = HIGH + 0.66, peg = turned([...Array.from({ length: 22 }, (_, i) => [0.48 * sin(i * 0.13), top + 0.48 * cos(i * 0.13)]), [0.17, top - 0.45], [0.17, 0]], 40);
    made.add(peg, 1, { gloss: 0.86 }).set(0, [0, 0, DOWN], level, one, rgb(paper.red));
    const thread = made.add(cord([[0, 0, 0], [0, 1, 0]], 0.02), 1, { gloss: 0.1 }), out = ([x, y, z]: number[]) => [x, HIGH + z, DOWN - y];
    thread.set(0, none, level, one, cream);
    const turn = swings(0, 24, 3.6), swing = swings(0, 30, 2.2);
    let moves = false, before = 0;
    play("tag", {
      alive: () => moves,
      draw(p, now, scale) {
        const aims = [(p > 0.51 ? PI : 0) - 0.3 - 0.3 * sin(7 * p), 0.12 * sin(10 * p)], spent = min(0.034, (now - before) / 1000);
        if (still || !before) { [turn.at, swing.at] = aims; moves = false; } else moves = [turn, swing].map((one, i) => one.to(aims[i], spent)).some(Boolean);
        before = now;
        const [sy, cy] = half(turn.at), [sz, cz] = half(swing.at), q = [-sz * sy, cz * sy, sz * cy, cz * cy], r = SQRT1_2, [s, c] = [sin(swing.at), cos(swing.at)], eye = [LONG * s, -LONG * c, 0];
        const whole = [r * q[0] - r * q[3], r * q[1] + r * q[2], r * q[2] - r * q[1], r * q[3] + r * q[0]];
        for (const [thing, tint] of parts) thing.set(0, out(eye), whole, one, tint);
        const local = (y: number, z: number) => { const x = z * sin(turn.at); return [eye[0] + x * c - y * s, eye[1] + x * s + y * c, z * cos(turn.at)]; };
        const over = Array.from({ length: 7 }, (_, i) => { const a = PI * (1 - i / 6) + swing.at; return [0.21 * cos(a), 0.21 * sin(a), 0]; });
        const loop = smooth([...over, local(0.42, -0.24), local(0.2, -0.12), local(0.2, 0.12), local(0.42, 0.24), over[0], over[1]], 6);
        thread.shape(cord(loop.map(out), 0.035, 8));
        const { wide, high } = made.fit(), unit = min(high / 10.5, wide / 6.4);
        made.draw(camera({ from: around(none, 30, 0, 1.46), to: none, pin: none, at: [wide / 2, high / 2 - 0.2 * unit], unit, wide, high }), scale);
      },
      rest: () => made.refine(),
    });
  },

  async wave(canvas: OffscreenCanvas) {
    const made = await set("wave", canvas, { ...page, bounds: [[-10.6, 0, -6.8], [10.6, 4.6, 6.8]] });
    if (!made) return;
    const COUNT = 26, ROWS = 16, GAP = 0.78, SIZE = 0.66, FADE = 4.3, red = [1, 0.338, 0.2196], boxes = made.add(box(3), COUNT * ROWS, { low: box(1), round: 0.05, gloss: 0.42 });
    const comes = (p: number, n: number) => soft(part(p, n - 0.4, n + 0.3)), speed = (p: number) => max(1 - comes(p, 0.9), comes(p, 5));
    let spent = 1.2, before = 0;
    play("wave", {
      alive: () => !still && speed(views.wave.at) > 0.01,
      draw(p, now, scale) {
        const { wide, high } = made.fit(), dt = min(0.1, max(0, now - before) / 1000);
        before = now; if (!still) spent += dt * speed(p);
        const reach = (0.5 - 0.5 * cos(2 * PI * 0.125 * spent)) * 13, flat = 1 - comes(p, 0.9), [weighs, rises, full] = [2, 3, 4].map(n => max(flat, comes(p, n)));
        let i = 0;
        for (let r = 0; r < ROWS; r++) for (let c = 0; c < COUNT; c++) {
          const x = (c - (COUNT - 1) / 2) * GAP, z = (r - (ROWS - 1) / 2) * GAP, w = max(0, 1 - Math.abs(hypot(x + 7, z - 4) - reach) / FADE);
          const thin = 0.2 + (SIZE - 0.2) * full, tall = SIZE * (1 + 4.6 * w * rises) * (0.06 + 0.94 * max(full, rises * (0.25 + 0.75 * w))), tint = cream.map((n, k) => n + (red[k] - n) * w * weighs);
          boxes.set(i++, [x, tall / 2, z], level, [thin, tall, thin], tint);
        }
        const whole = wide / 25.6, most = min(wide / 15, high / 15.6), unit = whole > 0.8 * most ? min(whole, most) : most;
        made.draw(camera({ from: around(none, 34, 0.65, 0.52), to: none, pin: none, at: [max(12.4 * unit, wide / 2), high / 2 - 0.3 * unit], unit, wide, high }), scale);
      },
      rest: () => made.refine(),
    });
  },

  async sky(canvas: OffscreenCanvas) {
    const made = await set("sky", canvas, { toSun: [-0.42, 1, 0.7], sun: 0.95, air: 0.62, ground: [0.86, 0.74, 0.56], suns: 20, airs: 20, clear: 0.4, maps: [256, 256], lifts: [0.08, 0.1], most: 5e6, bounds: [[-6, -6, -2.4], [6, 6, 2.4]] });
    if (!made) return;
    const body = [[0.0001, 1.1], [0.21, 1.078], [0.42, 1.01], [0.62, 0.89], [0.79, 0.71], [0.92, 0.48], [0.99, 0.21], [1, -0.05], [0.95, -0.34], [0.84, -0.63], [0.67, -0.91], [0.47, -1.15], [0.28, -1.33], [0.14, -1.45], [0.075, -1.53]];
    const knot = [[0.115, -1.56], [0.125, -1.6], [0.085, -1.635], [0.1, -1.67], [0.17, -1.76], [0.18, -1.79], [0.15, -1.8], [0.0001, -1.74]];
    const marks = made.marks([1024, 512], names, (pen, lines, [wide, high]) => {
      const size = min(290, ...lines.map(({ width }) => 920 / width * 1000)), by = size / 1000;
      pen.beginPath();
      for (const [i, { rings }] of lines.entries()) {
        const x = wide / 2, y = high / 2 + size * (0.36 + 0.92 * (i - (lines.length - 1) / 2));
        for (const ring of rings) { for (let k = 0; k < ring.length; k += 2) pen[k ? "lineTo" : "moveTo"](x + ring[k] * by, y - ring[k + 1] * by); pen.closePath(); }
      }
      pen.fill("evenodd");
    });
    const tints = (["yellow", "red", "green", "sky"] as const).map(name => rgb(paper[name])), string = rgb("#4a4436");
    const balloons = made.add(turned([...smooth(body, 7), ...smooth(knot, 4)], 120), names.length, { low: turned(body, 40), gloss: 0.92, skin: 1, marks });
    const strings = made.add(cord(Array.from({ length: 61 }, (_, i) => [0, -i / 60, 0]), 0.009, 8), names.length, { gloss: 0.1, wave: 0.24, casts: false });
    let since = 0, from = 0;
    play("sky", {
      goal: () => 0,
      alive: () => !!since,
      draw(_, now, scale) {
        const { wide, high } = made.fit(), [unit, group] = formation(wide, high), [w, h] = [wide / unit, high / unit], t = since ? max(0, now - since) / 1000 : 2.5, up = h * (t + 0.03 * t * t) / 2.6 + (since ? (views.sky.at - from) * 0.5 / unit : 0);
        let left = 0;
        for (const [i, [side, behind, z]] of group.entries()) {
          const by = (EYE - z) / EYE, n = i * 2.4, spot = [side * w / 2 * by + 0.07 * sin(0.8 * t + n * 1.3), (up - (0.5 + behind) * h) * by - 1.12, z], long = 2.6 + 0.4 * sin(n);
          const tilt = 0.075 * sin(0.9 * t + n), yaw = 0.2 * sin(0.6 * t + n * 1.7) - Math.atan2(spot[0], EYE - z), a = tilt / 2, b = yaw / 2;
          balloons.set(i, spot, [-sin(b) * sin(a), sin(b) * cos(a), cos(b) * sin(a), cos(b) * cos(a)], one, tints[i], i);
          strings.set(i, [spot[0] + 1.62 * sin(tilt), spot[1] - 1.62 * cos(tilt), z], level, [1, long, 1], string, n);
          if (spot[1] - 1.7 - long < h / 2 * by) left++;
        }
        made.draw(camera({ from: [0, 0, EYE], to: none, pin: none, at: [wide / 2, high / 2], unit, wide, high }), scale, t);
        if (left || !since) return;
        since = 0;
        postMessage({ name: "sky", gone: true });
      },
    });
    fly = at => { from = at; since = performance.now(); turns.sky(); };
  },
};

self.addEventListener("message", ({ data: { name, canvas, file, seen, room, by, flies } }: MessageEvent<Update>) => {
  if (canvas) return scenes[name](canvas);
  if (file) return film.resolve(file);
  if (flies) return fly(flies);
  Object.assign(globalThis, { innerHeight: room, devicePixelRatio: by });
  for (const [name, view] of Object.entries(seen)) {
    const old = views[name];
    views[name] = { ...view, by };
    firsts[name]?.();
    if (old && (old.width !== view.width || old.height !== view.height || old.by !== by)) turns[name]?.();
  }
  wake();
});
