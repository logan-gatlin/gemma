import type { Letter, Shape } from "../shapes.js";
import type { Lighting, Scene, Stage } from "../stage.js";
import type { Bounds } from "../roll.js";

interface Page extends Bounds { id: string; by: number; room: number; seen: boolean; asks: boolean }
type Design = { shape: Shape; low?: Shape };
type Model = ReturnType<Scene["add"]>;
interface Chapter {
  set: Lighting;
  make(made: Scene, text: typeof words): (p: number, wide: number, high: number) => ReturnType<typeof camera>;
}
import words from "../art/chapters.json" with { type: "json" };
import { paper } from "../flower.js";
import { act, part, soft } from "../roll.js";
import { ball, box, cord, turned, word } from "../shapes.js";
import { around, camera, stage } from "../stage.js";

const { abs, cos, max, min, PI, sin, SQRT1_2 } = Math, none = [0, 0, 0], level = [0, 0, 0, 1], one = [1, 1, 1];
const rgb = (color: string) => [1, 3, 5].map(at => parseInt(color.slice(at, at + 2), 16) / 255), tints = Object.fromEntries(Object.entries(paper).map(([name, color]) => [name, rgb(color)]));
const middles = ({ letters }: { letters: Letter[] }) => letters.map(({ rings: [ring] }) => { const xs = ring.filter((_, i) => i % 2 === 0); return (min(...xs) + max(...xs)) / 20; });
const lay = ([x, y, z]: number[]) => [x, z, -y], flat = (turn = 0) => { const [s, c] = [sin(turn / 2) * SQRT1_2, cos(turn / 2) * SQRT1_2]; return [-c, s, s, c]; };
const scaled = ({ rings, cuts }: Letter) => ({ rings: rings.map(ring => ring.map(n => n / 10)), cuts });
const cut = ({ bevel, letters }: { bevel: number; letters: Letter[] }, deep: number) => word({ letters: letters.map(scaled) }, deep, bevel / 10);
const above = { toSun: [-0.62, 1, -0.75], soft: 0.11, sun: 0.95, air: 0.5 };
const over = (wide: number, high: number, unit: number, { far = 26, up = 1.5, at = [0.5, 0.5] } = {}) => camera({ from: around(none, far, 0, up), to: none, pin: none, at: [wide * at[0], high * at[1]], unit, wide, high });

const times = ([a, b, c, d]: number[], [e, f, g, h]: number[]) => [d * e + a * h + b * g - c * f, d * f - a * g + b * h + c * e, d * g + a * f - b * e + c * h, d * h - a * e - b * f - c * g];
const rounded = (line: number[][], r: number, fine = 6) => line.flatMap(([x, y], i) => {
  const a = line[i - 1], b = line[i + 1];
  if (!a || !b) return [[x, y]];
  const [from, to] = [a, b].map(([u, v]) => { const far = Math.hypot(u - x, v - y), by = min(r, far / 2) / far; return [x + (u - x) * by, y + (v - y) * by]; });
  return Array.from({ length: fine + 1 }, (_, k) => { const t = k / fine, s = 1 - t; return [s * s * from[0] + 2 * s * t * x + t * t * to[0], s * s * from[1] + 2 * s * t * y + t * t * to[1]]; });
});

const button = (r: number, h: number, edge: number, turns = 96) => ({ shape: turned(rounded([[0.0001, h], [r, h], [r, 0]], edge, 10), turns), low: turned(rounded([[0.0001, h], [r, h], [r, 0]], edge, 3), 28) });
const brick = { shape: box(6), low: box(1) }, spun = (turn: number) => [0, sin(turn / 2), 0, cos(turn / 2)];
const puts = (made: Scene) => (shape: Shape | Design, tint: string | number[], gloss = 0.7, number = 1, more: Parameters<Scene["add"]>[2] = {}) => { const { shape: full, low } = "shape" in shape ? shape : { shape }, thing = made.add(full, number, { low, gloss, ...more }); return (i: number, spot: number[], turn = level, size = one, now = tint) => thing.set(i, lay(spot), turn, size, typeof now === "string" ? tints[now] : now); };
function braid(made: Scene, fine = 480) {
  const P = 5, K = 5, R = 3.2, A = 0.66, D = 0.42, B = 0.36;
  const strand = (j: number, count: number, sides: number) => cord(Array.from({ length: count + 2 }, (_, i) => { const t = 2 * PI * i / count, f = K * t + 2 * PI * j / P, r = R + A * cos(f); return lay([r * cos(t), r * sin(t), D / 2 + B + B * sin((P - 1) * f)]); }), D / 2, sides);
  const strands = ["red", "yellow", "cream", "royal", "green"].map((name, j) => [made.add(strand(j, fine, 28), 1, { low: strand(j, 160, 8), gloss: 0.85 }), tints[name]] as const);
  return (spot: number[], turn: number, size = 1) => { for (const [thing, tint] of strands) thing.set(0, lay(spot), spun(turn), [size, size, size], tint); };
}
function eyes(made: Scene) {
  const put = puts(made), rims = put(button(1.46, 0.34, 0.1), "ink", 0.5, 2), dials = put(button(1.28, 0.95, 0.22), "cream", 0.85, 2), pupils = put(button(0.5, 0.12, 0.06, 64), "ink", 0.95, 2), glints = put(button(0.13, 0.03, 0.015, 32), "cream", 0.4, 2);
  return (i: number, [x, y, z]: number[], look: number, size = 1) => {
    const all = [size, size, size], u = 0.62 * cos(look), v = 0.62 * sin(look);
    for (const [put, dx, dy, dz] of [[rims, 0, 0, 0], [dials, 0, 0, 0], [pupils, u, v, 0.92], [glints, u + 0.16, v + 0.18, 1.03]] as const) put(i, [x + dx * size, y + dy * size, z + dz * size], level, all);
  };
}

const scenes: Record<string, Chapter> = {
  book: {
    set: { ...above, toSun: [-0.55, 1, 0.6], bounds: [[-17, 0, -9], [17, 3.2, 9]], ground: [0.13, 0.07, 0.34], shade: [0.02, 0, 0.1], dark: 1.1 },
    make(made, { book }) {
      const W = 10.4, H = 11.6, T = 1.7, B = 0.2, TOP = T + 2 * B, MID = 0.2, put = puts(made), plum = [0.4, 0.17, 0.86], gilt = [1, 0.74, 0.2];
      const flat2 = (ring: number[][], cuts: number[], deep: number) => word({ letters: [{ rings: [ring.flat()], cuts }] }, deep, 0.02)[0];
      const star = (points: number, inner: number, deep = 0.12) => flat2(Array.from({ length: 2 * points }, (_, k) => { const a = PI / 2 + k * PI / points, r = k % 2 ? inner : 1; return [r * cos(a), r * sin(a)]; }),
        [...Array.from({ length: points }, (_, i) => [(2 * i + 2 * points - 1) % (2 * points), 2 * i, 2 * i + 1]), ...Array.from({ length: points - 2 }, (_, j) => [1, 2 * j + 3, 2 * j + 5])].flat(), deep);
      const moon = (() => {
        const N = 40, R = 0.8, C = 0.42, x = (1 - R * R + C * C) / (2 * C), tip = Math.atan2(Math.sqrt(1 - x * x), x), dip = Math.atan2(Math.sqrt(1 - x * x), x - C) - 0.02;
        const outer = Array.from({ length: N }, (_, i) => { const a = tip + (2 * PI - 2 * tip) * i / (N - 1); return [cos(a), sin(a)]; }), within = Array.from({ length: N }, (_, i) => { const a = -dip + 2 * dip * i / (N - 1); return [C - R * cos(a), R * sin(a)]; });
        return flat2([...outer, ...within], Array.from({ length: N - 1 }, (_, i) => [i, i + 1, 2 * N - 2 - i, i, 2 * N - 2 - i, 2 * N - 1 - i]).flat(), 0.14);
      })();
      const boards = put(brick, plum, 0.3, 2, { round: 0.08 }), spine = put(brick, plum, 0.3, 1, { round: 0.34 }), pages = put(brick, "cream", 0.2, 1, { round: 0.04 });
      const metal: number[][][] = [
        ...[-2, -1, 0, 1, 2].map(i => [[-W / 2 + 0.2, i * H / 5.4, TOP / 2], [0.86, TOP + 0.1, 0.3]]),
        ...[-1, 1].flatMap(side => [B / 2, TOP - B / 2].map(z => [[W / 2 - 0.36, side * (H / 2 - 0.36), z], [0.8, B + 0.12, 0.8]])),
        ...[-1, 1].flatMap(side => [[[MID, side * (H / 2 - 0.8), TOP + 0.02], [W - 2.3, 0.08, 0.12]], [[MID, side * (H / 2 - 1.08), TOP + 0.02], [W - 2.86, 0.06, 0.05]]]),
        ...[-1, 1].flatMap(side => [[[MID + side * (W / 2 - 1.15), 0, TOP + 0.02], [0.12, 0.08, H - 1.6]], [[MID + side * (W / 2 - 1.43), 0, TOP + 0.02], [0.05, 0.06, H - 2.16]]]),
        ...[-1, 1].map(side => [[MID + side * 2.1, 2.3, TOP + 0.02], [2.6, 0.07, 0.06]]),
      ], gold = put(brick, gilt, 0.9, metal.length, { round: 0.03 });
      const title = cut(book, 0.16).map(shape => made.add(shape, 1, { gloss: 0.8 })), crescent = put(moon, gilt, 0.9), seal = put({ shape: turned(rounded([[2.72, 0], [2.72, 0.08], [2.84, 0.08], [2.84, 0]], 0.03, 3), 120), low: turned([[2.72, 0], [2.72, 0.08], [2.84, 0.08], [2.84, 0]], 40) }, gilt, 0.9), big = put(star(5, 0.4, 0.16), gilt, 0.9), gem = put({ shape: turned([[0.0001, 0.34], [0.2, 0.34], [0.5, 0.1], [0.0001, -0.5]], 8), low: turned([[0.0001, 0.34], [0.2, 0.34], [0.5, 0.1], [0.0001, -0.5]], 8) }, "pink", 0.95, 3);
      const near = [[-3.05, 1.5, 0.34], [3.1, 1.45, 0.26], [-3.1, -4.05, 0.26], [3.05, -4.1, 0.34], [1.75, -2.75, 0.2], [0.35, 0.35, 0.15], [2.1, -0.6, 0.13]];
      let seed = 11;
      const chance = () => { seed = seed * 16807 % 2147483647; return seed / 2147483647; }, far: number[][] = [];
      while (far.length < 64) { const x = (chance() - 0.5) * 34, y = (chance() - 0.5) * 17; if (abs(x) > W / 2 + 0.8 || abs(y) > H / 2 + 0.8) far.push([x, y, 0.22 + 0.8 * chance() ** 2.4, chance() * PI, chance() * 2 * PI, chance()]); }
      const sparks = put(star(4, 0.3), gilt, 0.9, near.length + far.length), shades = [gilt, tints.cream, tints.pink, [0.72, 0.56, 1]];
      const line = Array.from({ length: 41 }, (_, i) => { const t = i / 40; return [1.9 + 0.5 * t * t + 0.14 * sin(8 * t), -H / 2 + 1.2 - 3.4 * t, B + T * 0.56 + (0.1 - B - T * 0.56) * soft(part(t, 0.3, 0.75))]; });
      const tie = put({ shape: cord(line.map(lay), 0.085, 12), low: cord(line.map(lay), 0.085, 5) }, "pink", 0.5), bead = put({ shape: ball(24, 40), low: ball(10, 16) }, gilt, 0.9);
      return (p, wide, high) => {
        for (const [i, z] of [B / 2, TOP - B / 2].entries()) boards(i, [0, 0, z], level, [W, B, H]);
        spine(0, [-W / 2 + 0.2, 0, TOP / 2], level, [0.78, TOP, H]);
        pages(0, [0.12, 0, TOP / 2], level, [W - 0.62, T, H - 0.5]);
        for (const [i, [spot, size]] of metal.entries()) gold(i, spot, level, size);
        for (const letter of title) letter.set(0, lay([MID, 2.95, TOP + 0.05]), flat(), [0.9, 0.9, 1], gilt);
        for (const [i, x] of [-0.62, 0, 0.62].entries()) gem(i, [MID + x * (i === 1 ? 1 : 6.1), 2.3, TOP + 0.1], spun(PI / 8 + (p - 0.5) * (i === 1 ? 4 : -4)), i === 1 ? [0.62, 0.3, 0.62] : [0.34, 0.2, 0.34]);
        seal(0, [MID, -1.5, TOP]);
        crescent(0, [MID - 0.25, -1.65, TOP + 0.06], flat(0.62), [2.05, 2.05, 1]);
        big(0, [MID + 0.72, -0.98, TOP + 0.07], flat(-1.4 * (p - 0.5)), [0.74, 0.74, 1]);
        for (const [i, [x, y, size]] of near.entries()) { const now = size * (0.72 + 0.28 * sin(i * 2.4 + p * 14)); sparks(i, [MID + x, y, TOP + 0.05], flat(i + 2 * p), [now, now, 1]); }
        for (const [i, [x, y, size, turn, phase, kind]] of far.entries()) { const now = size * (0.55 + 0.45 * sin(phase + p * 12)); sparks(near.length + i, [x, y, 0.06], flat(turn + 1.5 * (p - 0.5)), [now, now, 1], shades[Math.floor(kind * shades.length)]); }
        tie(0, none);
        bead(0, [line[40][0], line[40][1], 0.17], level, [0.34, 0.34, 0.34]);
        return over(wide, high, min(high / 15.4, wide / 13.2), { far: 34, up: 1.5, at: [0.5, 0.5] });
      };
    },
  },
  node: {
    set: { ...above, bounds: [[-5.6, 0, -5.6], [5.6, 2.2, 5.6]], ground: [0.32, 0.62, 0.78], shade: [0.004, 0.1, 0.3] },
    make(made, { node }) {
      const ring = braid(made);
      for (const letter of cut(node, 0.24)) made.add(letter, 1, { gloss: 0.4 }).set(0, [0, 0.42, 0.62], flat(), [1.24, 1.24, 1.7], tints.cream);
      return (p, wide, high) => {
        ring(none, (p - 0.5) * 1.9);
        return over(wide, high, min(0.9 * high, 0.93 * wide) / 8.4);
      };
    },
  },
  values: {
    set: { ...above, bounds: [[-10, 0, -7], [10, 1.4, 7]], ground: [0.9, 0.3, 0.2], shade: [0.4, 0.01, 0.006], dark: 1.05 },
    make(made, { values }) {
      const COUNT = 22, HOLE = 0.09, lathe = (line: number[][], r: number, turns = 56) => ({ shape: turned(rounded(line, r), turns), low: turned(rounded(line, r, 2), 18) });
      const kinds: Record<string, Design & { long: number; round?: number; thing?: Model }> = {
        cube: { shape: box(5), low: box(1), round: 0.09, long: 0.94 },
        ball: { shape: ball(40, 64), low: ball(12, 20), long: 1 },
        disc: { ...lathe([[HOLE, 0.17], [0.5, 0.17], [0.5, -0.17], [HOLE, -0.17]], 0.1), long: 0.34 },
        barrel: { ...lathe([[HOLE, 0.44], [0.3, 0.44], [0.5, 0.2], [0.5, -0.2], [0.3, -0.44], [HOLE, -0.44]], 0.16), long: 0.88 },
        cone: { ...lathe([[HOLE, 0.45], [0.16, 0.45], [0.52, -0.45], [HOLE, -0.45]], 0.1), long: 0.9 },
        spool: { ...lathe([[HOLE, 0.42], [0.5, 0.42], [0.5, 0.2], [0.24, 0.12], [0.24, -0.12], [0.5, -0.2], [0.5, -0.42], [HOLE, -0.42]], 0.09), long: 0.84 },
        diamond: { ...lathe([[HOLE, 0.52], [0.14, 0.52], [0.52, 0], [0.14, -0.52], [HOLE, -0.52]], 0.12), long: 1.04 },
      };
      let seed = 7;
      const chance = () => { seed = seed * 16807 % 2147483647; return seed / 2147483647; }, choose = (list: string[], ...not: string[]) => { const left = list.filter(one => !not.includes(one)); return left[Math.floor(chance() * left.length)]; };
      const beads: { c: number; kind: string; tint: number[]; y: number; spin: number; letter: number; i?: number }[] = [];
      for (let c = 0; c < COUNT; c++) {
        const inner = c - (COUNT / 2 - 3), letter = inner >= 0 && inner < 6 ? inner : -1;
        const shift = chance();
        for (const way of [1, -1]) {
          let at = letter < 0 ? shift : way * 0.49, before = ["cube", "cream"];
          for (let n = 0; abs(at) < 11.5; n++) {
            const kind = choose(["ball", "ball", "cube", "disc", "disc", "disc", "barrel", "cone", "spool", "diamond"], before[0] === "disc" && chance() < 0.6 ? "" : before[0]), tint = choose(["cream", "yellow", "sky", "pink", "royal", "green", "violet", "sky", "cream", "yellow", "ink"], before[1]), { long } = kinds[kind];
            beads.push({ c, kind, tint: tints[tint], y: at + way * long / 2, spin: chance() * 6, letter: -1 });
            at += way * (long + 0.012); before = [kind, tint];
          }
        }
        if (letter >= 0) beads.push({ c, kind: "cube", tint: tints.cream, y: 0, spin: 0, letter });
      }
      for (const [name, kind] of Object.entries(kinds)) { const own = beads.filter(one => one.kind === name); kind.thing = made.add(kind.shape, own.length, { low: kind.low, round: kind.round ?? 0, gloss: 0.8 }); for (const [i, bead] of own.entries()) bead.i = i; }
      const strings = made.add(cord([[0, 0, 12], [0, 0, -12]], 0.05, 8), COUNT, { gloss: 0.1 }), glyphs = cut(values, 0.1).map(shape => made.add(shape, 1, { gloss: 0.3, casts: false }));
      const ends = middles(values);
      return (p, wide, high) => {
        const unit = min(wide / 7.5, max(wide / 15, high / 7.8)), gap = 1.22, t = 2 * p - 1, away = Math.sign(t) * max(0, abs(t) - 0.05) ** 1.25;
        for (const bead of beads) {
          const pace = [2.6, -3.4, 4.4, -2.2, 3.7, -4.2][bead.c % 6] * away, x = (bead.c - (COUNT - 1) / 2) * gap, y = bead.y + pace, letter = bead.letter;
          const roll = (letter < 0 ? bead.spin : 0) + pace * 0.9, turn = [0, 0, -sin(roll / 2), cos(roll / 2)];
          kinds[bead.kind].thing!.set(bead.i!, [x, 0.52, -y], bead.kind === "cube" ? turn : times(turn, [-SQRT1_2, 0, 0, SQRT1_2]), bead.kind === "cube" ? [0.94, 0.94, 0.94] : one, bead.tint);
          if (letter >= 0) { const s = 0.84, up = times(turn, flat()), [ox, oy] = [-ends[letter] * s, 0.47], c = cos(-roll), z = sin(-roll); glyphs[letter].set(0, [x + ox * c - oy * z, 0.52 + ox * z + oy * c, -y + 0.31 * s * (letter === 1 || letter > 2 ? 0.84 : 1)], up, [s, s, 1], tints.ink); }
        }
        for (let c = 0; c < COUNT; c++) strings.set(c, [(c - (COUNT - 1) / 2) * gap, 0.52, 0], level, one, tints.cream);
        return over(wide, high, unit);
      };
    },
  },
  face: {
    set: { ...above, bounds: [[-10, 0, -6], [10, 1.8, 6]], ground: [0.9, 0.66, 0.16], shade: [0.42, 0.13, 0], dark: 1.05 },
    make(made, { face }) {
      const put = puts(made), eye = eyes(made), EYE = [1.93, 1.75];
      const lashes = put(brick, "ink", 0.4, 14, { round: 0.06 }), brows = put(brick, "royal", 0.8, 2, { round: 0.27 });
      const slot = put(brick, "ink", 0.4, 1, { round: 0.1 }), cap = put(brick, "red", 0.75, 1, { round: 0.14 }), line = put(brick, "cream", 0.5, 1, { round: 0.03 }), cheeks = put(button(0.6, 0.5, 0.32, 64), "pink", 0.8, 2);
      const keys = put(brick, "cream", 0.75, 4, { round: 0.13 }), glyphs = cut(face, 0.1).map(shape => made.add(shape, 1, { gloss: 0.3, casts: false })), centers = middles(face);
      const lips = ([["red", 1.26, 0.34, 0.75], ["ink", 0.98, 0.56, 0.3]] as const).map(([tint, r, tall, gloss]) => ({ band: made.add(cord([[0, 0, 0], [1, 0, 0]], r, 40), 1, { gloss }), ends: made.add(ball(24, 48), 2, { low: ball(8, 16), gloss }), tint: tints[tint], r, tall }));
      const cable = ([["green", 4.45, 2.5, 9.9, 4, 0.4], ["royal", 4.65, 1.55, 9.9, 0.7, 2.1], ["red", 4.45, 0.6, 9.9, -2.9, 3.9], ["violet", 0.55, 6.15, 1.7, 9, 1.2], ["red", 1.75, 6.05, 4.4, 8.6, 3.1], ["green", 2.95, 5.8, 7, 7.6, 5]] as const).flatMap(([tint, ...rest]): [string, number, ...typeof rest][] => [[tint, 1, ...rest], [{ green: "red", red: "sky", royal: "pink", violet: "green" }[tint], -1, ...rest]]);
      const ropes = cable.map(() => made.add(cord([[0, 0, 0], [1, 0, 0]], 0.13, 16), 1, { gloss: 0.7 })), plugs = put(button(0.3, 0.7, 0.1, 40), "ink", 0.7, cable.length), rings = put(button(0.44, 0.16, 0.06, 40), "cream", 0.9, cable.length);
      return (p, wide, high) => {
        const open = part(p, 0.16, 0.62), t = p - 0.5, unit = min(wide / 7.7, high / 10), look = -PI / 2 - 5.4 * t;
        for (const [i, side] of [-1, 1].entries()) {
          const x = side * EYE[0];
          eye(i, [x, EYE[1], 0], look - side * 0.45);
          for (let k = 0; k < 7; k++) { const a = PI / 2 + (k - 3) * 0.32; lashes(i * 7 + k, [x + 1.66 * cos(a), EYE[1] + 1.66 * sin(a), 0.06], spun(a), [0.22, 0.12, 0.11]); }
          brows(i, [x * 1.02, 3.86 + 0.42 * open, 0.3], spun(side * (0.36 - 0.62 * open)), [2.3, 0.56, 0.56]);
          cheeks(i, [side * 3, -0.75 + 0.12 * open, 0]);
        }
        const nose = -0.95 + 0.75 * open;
        slot(0, [0, -0.35, 0.05], level, [0.36, 0.1, 2.3]); cap(0, [0, nose, 0.42], level, [1.02, 0.72, 0.6]); line(0, [0, nose, 0.79], level, [0.76, 0.05, 0.07]);
        const bend = -0.09 + 0.3 * open, low = -3.02 - 0.3 * open, curve = (s: number) => [sin(bend * s) / bend, low + (1 - cos(bend * s)) / bend, 0];
        const reach = 2.42;
        for (const { band, ends, tint, r, tall } of lips) {
          band.shape(cord(Array.from({ length: 33 }, (_, i) => lay(curve(reach * (i / 16 - 1)))), r, 36)); band.set(0, none, level, [1, tall / r, 1], tint);
          for (const [i, s] of [-reach, reach].entries()) ends.set(i, lay(curve(s)), level, [2 * r, 2 * tall, 2 * r], tint);
        }
        for (const [i, glyph] of glyphs.entries()) {
          const s = (i - 1.5) * 1.3, a = bend * s, [x, y] = curve(s), push = 0.24 * max(0, 1 - abs(part(p, 0.56, 0.92) * 5 - 0.5 - i)), up = 0.66 - push, size = 1.08;
          keys(i, [x, y, up], spun(a), [1.2, 0.72, 1.5]);
          const ox = -centers[i] * size, oy = (i ? -0.26 : -0.375) * size;
          glyph.set(0, lay([x + ox * cos(a) - oy * sin(a), y + ox * sin(a) + oy * cos(a), up + 0.37]), flat(a), [size, size, 1], tints.ink);
        }
        for (const [i, [tint, side, x, y, least, toY, n]] of cable.entries()) {
          const toX = y < 5 ? max(least, wide / unit / 2 + 0.4) : least;
          if (x + 0.5 > wide / unit / 2 || y + 0.5 > high / unit / 2) { ropes[i].set(0, none, level, none, tints[tint]); for (const put of [plugs, rings]) put(i, none, level, none); continue; }
          const far = Math.hypot(toX - x, toY - y), [ux, uy] = [(toX - x) / far, (toY - y) / far];
          ropes[i].shape(cord(Array.from({ length: 53 }, (_, k) => {
            const d = far * (k / 52) ** 1.6, a = min(PI / 2, d * 4.5), e = max(0, d - PI / 9), along = 0.22 * (1 - cos(a)) + e, up = 0.6 + 0.22 * sin(a) - 0.345 * (1 - cos(min(PI, e * 2.2))), sway = 0.55 * sin(1.35 * d + n + 4 * t) * min(1, 0.5 * d) * min(1, d / far + 0.4);
            return lay([side * (x + ux * along - uy * sway), y + uy * along + ux * sway, up]);
          }), 0.13, 14));
          ropes[i].set(0, none, level, one, tints[tint]); plugs(i, [side * x, y, 0]); rings(i, [side * x, y, 0]);
        }
        return over(wide, high, unit);
      };
    },
  },
  project: {
    set: { ...above, toSun: [-0.75, 1, 0.55], bounds: [[-9, 0, -6], [9, 3.4, 6]], ground: [0.6, 0.5, 0.9], shade: [0.1, 0.03, 0.4], dark: 1.05 },
    make(made, { project }) {
      const FAR = 44, DEEP = 12, STEP = 0.56, sheet = (long: number, tall: number, r: number) => {
        const top = rounded([[FAR, 0], [long / 2 + 0.36, 0], [long / 2, tall], [-long / 2, tall], [-long / 2 - 0.36, 0], [-FAR, 0]], r, 10), n = top.length, ring = [...top.toReversed().map(([x]) => [x, -DEEP]), ...top];
        return word({ letters: [{ rings: [ring.flat()], cuts: Array.from({ length: n - 1 }, (_, i) => [i, i + 1, 2 * n - 2 - i, i, 2 * n - 2 - i, 2 * n - 1 - i]).flat() }] }, 0.12, 0.05)[0];
      };
      const put = puts(made), shape = sheet(1.8, 0.6, 0.2), layers = ([["royal", -0.62], ["sky", 0.5], ["yellow", -0.2], ["green", 0.62], ["red", -0.56]] as const).map(([tint, at]) => ({ thing: made.add(shape, 1, { gloss: 0.35 }), tint: tints[tint], at }));
      const text = cut(project, 0.24).map(shape => made.add(shape, 1, { gloss: 0.4 }));
      const ring = braid(made, 240), eye = eyes(made), film = put(brick, "ink", 0.6, 1, { round: 0.05 }), holes = put(brick, "cream", 0.3, 24, { round: 0.03, casts: false }), shots = ["yellow", "pink", "sky", "red"].map(tint => put(brick, tint, 0.8, 1, { round: 0.03, casts: false }));
      const beads = ["red", "cream", "royal", "violet", "pink"].map(tint => put({ shape: ball(24, 40), low: ball(10, 16) }, tint, 0.85, 4)), string = put(cord(Array.from({ length: 61 }, (_, i) => [1.75 * cos(PI * i / 60), 0, -1.75 * sin(PI * i / 60)]), 0.035, 8), "ink", 0.2);
      const page = put(brick, "cream", 0.3, 1, { round: 0.04 }), lines = ([["ink", 0.5, 0], ["red", 0.9, 0.16], ["royal", 0.62, 0.16], ["red", 0.8, 0.32], ["green", 0.5, 0.32]] as const).map(([tint, long, x], i) => { const line = put(brick, tint, 0.3, 1, { round: 0.02, casts: false }); return (spot: number[], turn: number) => line(0, [spot[0] + (-0.62 + x + long / 2) * cos(turn) - (0.8 - i * 0.27) * sin(turn), spot[1] + (-0.62 + x + long / 2) * sin(turn) + (0.8 - i * 0.27) * cos(turn), spot[2] + 0.09], spun(turn), [long, 0.04, 0.1]); });
      return (p, wide, high) => {
        const unit = min(wide / 7.4, high / 8.2), [w, h] = [wide / unit, high / unit], open = 0.35 + 1.3 * p, size = min(0.81 * w / 4.24, 0.225 * h);
        const front = -0.13 * h, edge = (i: number) => front + (4 - i) * 0.092 * h * open, out = (n: number) => soft(part(p, 0.1 + n * 0.07, 0.34 + n * 0.07));
        for (const [i, { thing, tint, at }] of layers.entries()) thing.set(0, lay([at * w * 0.62, edge(i), i * STEP + 0.1]), flat(), one, tint);
        for (const letter of text) letter.set(0, lay([0, (front - 0.46 * h) / 2 - 0.27 * size, 4 * STEP + 0.27]), flat(), [size, size, 1], tints.cream);
        ring([0.2 * w, edge(0) - 1.9 + 1.7 * out(0), -0.02], 2.4 * p, 0.42);
        for (const [i, side] of [-1, 1].entries()) eye(i, [-0.27 * w + side * 0.62, edge(1) - 0.8 + 1.12 * out(1), STEP - 0.42], 0.35 + 3 * (p - 0.5) - side * 0.2, 0.38);
        const tilt = -0.14, reel = [0.33 * w, edge(2) - 1.6 + 1.5 * out(2), 2 * STEP - 0.24], slide = (x: number, y: number, z: number) => [reel[0] + x * cos(tilt) - y * sin(tilt), reel[1] + x * sin(tilt) + y * cos(tilt), reel[2] + z];
        film(0, reel, spun(tilt), [1.35, 0.1, 3.2]);
        for (let i = 0; i < 24; i++) holes(i, slide((i % 2 - 0.5) * 1.12, 1.45 - (i >> 1) * 0.264, 0.05), spun(tilt), [0.11, 0.03, 0.13]);
        for (const [i, shot] of shots.entries()) shot(0, slide(0, 1.17 - i * 0.78, 0.05), spun(tilt), [0.86, 0.04, 0.66]);
        const arch = [-0.06 * w, edge(3) - 2 + 1.35 * out(3), 3 * STEP - 0.24];
        string(0, arch);
        for (let i = 0; i < 20; i++) { const a = PI * (i + 0.5) / 20 + 0.5 * (p - 0.5), wide = i % 2 ? 0.36 : 0.52; beads[i % 5](i / 5 | 0, [arch[0] + 1.75 * cos(a), arch[1] + 1.75 * sin(a), arch[2]], level, [wide, wide, wide]); }
        const note = [0.24 * w, edge(4) - 1.1 + 1.45 * out(4), 4 * STEP - 0.2];
        page(0, note, spun(0.1), [1.6, 0.08, 2.1]);
        for (const line of lines) line(note, 0.1);
        return over(wide, high, unit);
      };
    },
  },
};

let all: Stage | null, view: Page | undefined, still: boolean;
const acts = new Map<string, ReturnType<typeof act>>();
function open(id: string) {
  const { set, make } = scenes[id], scene = all!.scene(set), pose = make(scene, words);
  acts.set(id, act({ getBoundingClientRect: () => view?.id === id ? view : { width: 0, height: NaN, top: NaN, bottom: NaN } }, {
    goal: ({ top, height }) => still ? 0.5 : part(innerHeight - top, 0, innerHeight + height),
    draw(p, _, scale) {
      if (view?.id !== id) return;
      const { wide, high } = all!.fit();
      scene.draw(pose(p, wide, high), scale);
      if (view.asks) postMessage({ drawn: id });
      view.asks = false;
    },
    rest: () => view?.seen && scene.refine(),
  }));
}
function rest() {
  const next = Object.keys(scenes).find(id => !acts.has(id));
  if (next) { open(next); setTimeout(rest, 20); }
}
function look(fresh?: boolean) {
  if (!all || !view?.id) return;
  if (acts.has(view.id)) acts.get(view.id)!(fresh);
  else open(view.id);
}
self.addEventListener("message", async ({ data }: MessageEvent<Page & { canvas?: OffscreenCanvas; still: boolean }>) => {
  if (!data.canvas) {
    const fresh = !view?.seen;
    view = data;
    Object.assign(globalThis, { innerHeight: view.room, devicePixelRatio: view.by });
    return look(fresh);
  }
  still = data.still;
  all = await stage(data.canvas, { suns: 16, airs: 20 }, () => view!);
  if (!all) return postMessage({ lost: true });
  data.canvas.addEventListener("webglcontextlost", () => postMessage({ lost: true }));
  look();
  setTimeout(rest, 60);
});
