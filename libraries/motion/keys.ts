import { array, choice, number, optional, struct, vector, type Vector2 } from "@gemma/core";
import { clamp, keysOf, memo } from "@gemma/core/internal.ts";

export const low = -0.5, high = 1.5;
export const gap = 0.001;
const ease = 0.42;

const shapes = ["Hold", "Linear", "Bezier"] as const;
export type Shape = typeof shapes[number];
export type Side = "in" | "out";
interface Arms { in?: Vector2; out?: Vector2 }
export interface Key extends Arms { at: number; value: number; shape?: Shape }
export type Keys = readonly Key[];
export const kind = array(struct({ at: number(), value: number(), shape: optional(choice(...shapes)), in: optional(vector(2)), out: optional(vector(2)) }));
export interface Way { readonly dx: number; readonly dy: number }

const eases: Record<"Smooth" | "Settle" | "Overshoot", Arms> = {
  Smooth: {},
  Settle: { out: [1 / 3, 1], in: [-1 / 3, 0] },
  Overshoot: { out: [1 / 3, 1.5], in: [-1 / 3, 0] },
};
export const forms = ["Hold", "Linear", ...keysOf(eases)] as const;
export type Form = typeof forms[number];

const shapeOf = (key: Key) => key.shape ?? "Bezier";
const tidy = (n: number) => Math.round(n * 1000) / 1000 || 0;

export function flaw(keys: Keys) {
  if (keys.length < 2) return "A curve needs two keys";
  for (const [i, { at, value, in: before, out }] of keys.entries()) {
    if (!(at >= 0 && at <= 1)) return "Keys lie between 0 and 1";
    if (i && !(at > keys[i - 1].at)) return "Keys must be in order, each at its own time";
    if (!(value >= low && value <= high)) return `Values lie between ${low} and ${high}`;
    if (before && before[0] > 0 || out && out[0] < 0) return "Arms must not cross their key";
  }
}

export function active(keys: Keys, i: number, side: Side) {
  const from = side === "in" ? i - 1 : i;
  return from >= 0 && from < keys.length - 1 && shapeOf(keys[from]) === "Bezier";
}

function pair(keys: Keys, i: number) {
  const a = keys[i], b = keys[i + 1], length = b.at - a.at;
  const cut = ({ value }: Key, [time, level]: Vector2): Vector2 => {
    const room = level < 0 ? value - low : high - value, share = level ? Math.min(1, room / Math.abs(level)) : 1;
    return [time * share, level * share];
  };
  const out = cut(a, a.out ?? [ease * length, 0]), into = cut(b, b.in ?? [-ease * length, 0]);
  const x = out[0] / length, y = -into[0] / length, reach = Math.max(1, x + y - Math.sqrt(x * y));
  const fit = ([time, level]: Vector2): Vector2 => [time / reach, level / reach];
  return [fit(out), fit(into)] as const;
}
export const arm = (keys: Keys, i: number, side: Side) => side === "in" ? pair(keys, i - 1)[1] : pair(keys, i)[0];

export function points(keys: Keys, i: number): readonly [Vector2, Vector2, Vector2, Vector2] {
  const a = keys[i], b = keys[i + 1], [out, into] = pair(keys, i);
  return [[a.at, a.value], [a.at + out[0], a.value + out[1]], [b.at + into[0], b.value + into[1]], [b.at, b.value]];
}

const bendsOf = memo((keys: Keys) => keys.slice(1).map((_, i) => {
  const [a, b, c, d] = points(keys, i), length = d[0] - a[0];
  const x1 = 3 * (b[0] - a[0]) / length, x2 = 3 * (c[0] - b[0]) / length - x1;
  return { from: a[0], length, x1, x2, x3: 1 - x1 - x2, p: a[1], q: b[1], u: c[1], v: d[1] };
}));

function solve({ from, length, x1, x2, x3 }: ReturnType<typeof bendsOf>[number], time: number) {
  const f = (time - from) / length;
  let low = 0, high = 1, s = f;
  for (let i = 0; i < 64; i++) {
    const miss = ((x3 * s + x2) * s + x1) * s - f, step = miss / ((3 * x3 * s + 2 * x2) * s + x1), next = s - step;
    if (miss === 0) break;
    if (Math.abs(step) < 1e-9) return next;
    if (miss > 0) high = s;
    else low = s;
    s = next > low && next < high ? next : (low + high) / 2;
  }
  return s;
}

export function sample(keys: Keys, time: number) {
  const first = keys[0], last = keys[keys.length - 1];
  if (time <= first.at) return first.value;
  if (time >= last.at) return last.value;
  let i = 0;
  while (keys[i + 1].at <= time) i++;
  const a = keys[i], b = keys[i + 1], shape = shapeOf(a);
  if (time === a.at || shape === "Hold") return a.value;
  if (shape === "Linear") return a.value + (b.value - a.value) * ((time - a.at) / (b.at - a.at));
  const bend = bendsOf(keys)[i], s = solve(bend, time), r = 1 - s;
  return r * r * r * bend.p + 3 * r * r * s * bend.q + 3 * r * s * s * bend.u + s * s * s * bend.v;
}

export function velocity(keys: Keys, i: number, part: number) {
  const a = keys[i], b = keys[i + 1], shape = shapeOf(a);
  if (shape === "Hold") return 0;
  if (shape === "Linear") return (b.value - a.value) / (b.at - a.at);
  const bend = bendsOf(keys)[i], { x1, x2, x3, p, q, u, v, length } = bend;
  const s = solve(bend, a.at + part * length), r = 1 - s;
  const dx = length * ((3 * x3 * s + 2 * x2) * s + x1);
  const dy = 3 * (r * r * (q - p) + 2 * r * s * (u - q) + s * s * (v - u));
  if (Math.abs(dx) < 1e-12 && (part === 0 || part === 1)) return velocity(keys, i, part === 0 ? 1e-6 : 1 - 1e-6);
  return dy / Math.max(dx, 1e-12);
}

const copy = (keys: Keys): Key[] => keys.map(key => ({ ...key }));

export function align(keys: Keys, i: number, side: Side, aspect: number) {
  const next = copy(keys), other = side === "in" ? "out" : "in";
  if (!active(keys, i, other)) return keys;
  const [time, value] = arm(keys, i, other), [x, y] = arm(keys, i, side), reach = Math.hypot(time * aspect, value);
  if (!reach) return keys;
  const length = Math.hypot(x * aspect, y) / reach;
  next[i][side] = [-time * length || 0, -value * length || 0];
  return next;
}

export function move(keys: Keys, i: number, [at, value]: Vector2, frames = 0) {
  const next = copy(keys);
  Object.assign(next[i], { at: frames ? snap(keys, i, at, frames) : clamp(at, ...span(keys, i)), value: clamp(value, low, high) });
  return next;
}

export function snap(keys: Keys, i: number, at: number, frames: number) {
  if (!frames) return tidy(at);
  const from = i ? Math.floor(keys[i - 1].at * frames + 1e-8) + 1 : 0;
  const to = i === keys.length - 1 ? frames : Math.ceil(keys[i + 1].at * frames - 1e-8) - 1;
  return from > to ? keys[i].at : clamp(Math.round(at * frames), from, to) / frames;
}

export function nudge(keys: Keys, i: number, { dx, dy }: Way, frames: number, step = 0.01) {
  const by = (n: number, way: number) => way ? tidy(n + way * step) : n;
  const at = frames ? keys[i].at + dx / frames : by(keys[i].at, dx);
  return move(keys, i, [at, by(keys[i].value, dy)], frames);
}

export function span(keys: Keys, i: number): Vector2 {
  const from = i ? tidy(keys[i - 1].at + gap) : 0;
  return [from, i < keys.length - 1 ? Math.max(from, tidy(keys[i + 1].at - gap)) : 1];
}

export function bend(keys: Keys, i: number, side: Side, [time, value]: Vector2, aspect: number, least: number) {
  const next = copy(keys), key = next[i], [x] = arm(keys, i, side), sign = side === "in" ? -1 : 1;
  let ahead = clamp(sign * time, 0, Math.max(Math.abs(keys[i + sign].at - key.at), Math.abs(x)));
  let level = clamp(value, low - key.value, high - key.value);
  const reach = Math.hypot(ahead * aspect, level);
  if (reach < least) [ahead, level] = reach ? [ahead * least / reach, level * least / reach] : [least / aspect, 0];
  key[side] = [sign * ahead || 0, level];
  return next;
}

export function insert(keys: Keys, time: number) {
  const next = copy(keys), value = clamp(sample(keys, time), low, high), last = keys.length - 1;
  if (keys.some(key => Math.abs(key.at - time) < gap - 1e-12)) return { keys, index: null };
  const before = keys.findIndex(key => key.at > time), index = before < 0 ? last + 1 : before;
  if (index === 0 || index > last) {
    const end = next[index ? last : 0], shape = shapeOf(keys[index ? last - 1 : 0]), side = index ? "out" : "in";
    const length = Math.abs(end.at - time) * ease;
    end[side] = [index ? length : -length, 0];
    if (index) end.shape = shape;
    next.splice(index, 0, { at: time, value, shape, [index ? "in" : "out"]: [index ? -length : length, 0] });
    return { keys: next, index };
  }
  const a = next[index - 1], b = next[index], shape = shapeOf(a), key: Key = { at: time, value, shape };
  if (shape === "Bezier") {
    const [p, q, u, v] = points(keys, index - 1), s = solve(bendsOf(keys)[index - 1], time);
    const mix = (m: Vector2, n: Vector2): Vector2 => [m[0] + (n[0] - m[0]) * s, m[1] + (n[1] - m[1]) * s], way = (m: Vector2, n: Vector2): Vector2 => [n[0] - m[0], n[1] - m[1]];
    const pq = mix(p, q), qu = mix(q, u), uv = mix(u, v), left = mix(pq, qu), right = mix(qu, uv), middle: Vector2 = [time, value];
    a.out = way(p, pq);
    key.in = way(middle, left);
    key.out = way(middle, right);
    b.in = way(v, uv);
  }
  next.splice(index, 0, key);
  return { keys: next, index };
}

export function remove(keys: Keys, i: number) {
  return keys.length <= 2 ? keys : keys.toSpliced(i, 1);
}

export function reshape(keys: Keys, i: number, form: Form) {
  const next = copy(keys), a = next[i], b = next[i + 1];
  a.shape = form === "Hold" || form === "Linear" ? form : "Bezier";
  if (form === "Hold" || form === "Linear") return next;
  for (const [key, side] of [[a, "out"], [b, "in"]] as const) {
    const arm = eases[form][side];
    delete key[side];
    if (arm) key[side] = [arm[0] * (b.at - a.at) || 0, arm[1] * (b.value - a.value) || 0];
  }
  return next;
}

export function formOf(keys: Keys, i: number) {
  const { shape = "Bezier", out } = keys[i], into = keys[i + 1].in;
  if (shape !== "Bezier") return shape;
  const near = (a?: Vector2, b?: Vector2) => a && b && a.every((n, axis) => Math.abs(n - b[axis]) < 1e-9);
  return (["Settle", "Overshoot"] as const).find(form => {
    const set = reshape(keys, i, form);
    return near(out, set[i].out) && near(into, set[i + 1].in);
  }) ?? "Smooth";
}
