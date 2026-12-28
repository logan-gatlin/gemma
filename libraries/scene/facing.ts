import type { Kind, Vector2, Vector3 } from "@gemma/core";
import { atMost, kindsOf, memo, plural, spaces, vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { positionOf } from "@gemma/motion/elements.ts";
import { limit } from "./layouts.ts";
import { numbersOf } from "./moved.ts";
import { bounded, eachFrame, isFrames, isTable, placesOf, type Frames, type Listed, type Places } from "./places.ts";
import { depths } from "./placing.ts";

export interface Stand { readonly length: number; readonly origin: Float64Array; readonly axes: Float64Array; readonly own: Float64Array }
export type Shares = number | readonly (number | null)[];
export interface Faced { readonly length: number; readonly x: Float64Array; readonly y: Float64Array; readonly z?: Float64Array; readonly origin: Float64Array; readonly sides?: Float64Array }
interface Asked { readonly targets: Float64Array; readonly deep: boolean; readonly solid: boolean; readonly strength: Shares; readonly each: boolean; readonly sides?: Float64Array | null; readonly rows?: readonly number[] }
type Several = Places | Frames;
type Point = Vector2 | Vector3 | { readonly position: Vector2 | Vector3 };
export type Targets = Point | Listed | readonly (Point | null)[];
const { atan2, cos, floor, hypot, max, sin } = Math, { cross, dot, plus, unit } = vectors, mostTargets = 1000;

export function depthsOf(kind?: Kind): (2 | 3)[] {
  return [...new Set(kindsOf(kind).flatMap((one): (2 | 3)[] => {
    if (one.fields) return one.fields.origin ? depths(one) : depthsOf(one.fields.position);
    if (one.type === "number") return [2];
    if (one.items) return one.items.type === "number" && one.length ? [one.length === 3 ? 3 : 2] : depthsOf(one.items);
    return [2, 3];
  }))];
}
function reaches(value: unknown): boolean {
  if (value === null || typeof value !== "object") return false;
  if (isTable(value)) return about(value).points.position?.length === 3;
  if (Array.isArray(value)) return typeof value[0] === "number" ? value.length > 2 : value.some(reaches);
  return "origin" in value ? reaches(value.origin) : "position" in value && reaches(value.position);
}
export function isDeep(kind: Kind | undefined, value: unknown) {
  const all = depthsOf(kind);
  return all.length === 1 ? all[0] === 3 : reaches(value);
}

function straightened(x: Vector3, y: Vector3, z: Vector3): readonly Vector3[] {
  const front = unit(z) ?? unit(cross(x, y)) ?? [0, 0, 1], level = (v: Vector3) => unit(plus(v, front, -dot(v, front)));
  const side = level(x) ?? level([1, 0, 0]) ?? [0, 1, 0], up = level(y) ?? cross(front, side);
  return [cross(up, front), up, front];
}
function straighten(axes: Float64Array, own: Float64Array, k: number) {
  const long = hypot(axes[k + 6], axes[k + 7], axes[k + 8]), x = axes[k + 6] / long, y = axes[k + 7] / long, z = axes[k + 8] / long;
  let a = axes[k + 3], b = axes[k + 4], c = axes[k + 5];
  const along = a * x + b * y + c * z, high = hypot(a, b, c), left = hypot(a -= along * x, b -= along * y, c -= along * z);
  if (!(long > 0 && left > 1e-9 * high)) {
    const [side, up, front] = [0, 3, 6].map((n): Vector3 => [axes[k + n], axes[k + n + 1], axes[k + n + 2]]);
    return own.set(straightened(side, up, front).flat(), k);
  }
  a /= left, b /= left, c /= left;
  own[k] = b * z - c * y, own[k + 1] = c * x - a * z, own[k + 2] = a * y - b * x;
  own[k + 3] = a, own[k + 4] = b, own[k + 5] = c;
  own[k + 6] = x, own[k + 7] = y, own[k + 8] = z;
}

const way = new Float64Array(9);
function standing(elements: Several): Stand {
  const { length } = elements, axes = new Float64Array(9 * length), own = new Float64Array(9 * length);
  if (isFrames(elements)) {
    const origin = new Float64Array(3 * length).fill(NaN);
    eachFrame(elements, (i, frame) => {
      for (let n = 0; n < 9; n++) axes[9 * i + n] = frame[n];
      for (let n = 0; n < 3; n++) origin[3 * i + n] = frame[9 + n];
      straighten(axes, own, 9 * i);
    });
    return { length, origin, axes, own };
  }
  const places = placesOf(elements), origin = Float64Array.from(numbersOf(places, "position")), rotation = numbersOf(places, "rotation"), scale = numbersOf(places, "scale");
  for (let i = 0; i < length; i++) {
    const at = 3 * i, up = scale[at + 1] < 0 ? -1 : 1, front = scale[at + 2] < 0 ? -1 : 1;
    spaces.axes(rotation[at], rotation[at + 1], rotation[at + 2], way);
    for (let n = 0; n < 9; n++) {
      const axis = n / 3 | 0;
      axes[9 * i + n] = way[n] * scale[at + axis];
      own[9 * i + n] = way[n] * (axis === 0 ? up * front : axis === 1 ? up : front);
    }
  }
  return { length, origin, axes, own };
}
export const standOf = memo((elements: Several) => {
  atMost(elements.length, limit, "places");
  const stand = standing(elements);
  bounded({ position: stand.origin, scale: stand.axes });
  return stand;
});

export const isSeveral = (given: Targets): given is Listed | readonly (Point | null)[] => isTable(given) || Array.isArray(given) && typeof given[0] !== "number";
function placed(given: Targets): Float64Array {
  if (isTable(given)) {
    const position = numbersOf(given, "position"), wide = position.length / max(1, given.length), found = new Float64Array(3 * given.length);
    for (let i = 0; i < found.length; i++) found[i] = i % 3 < wide ? position[wide * floor(i / 3) + i % 3] : 0;
    return found;
  }
  const list = isSeveral(given) ? given : [given], found = new Float64Array(3 * list.length);
  list.forEach((one, i) => found.set(positionOf(one) ?? [NaN, NaN, NaN], 3 * i));
  return found;
}
export const isThere = (points: Float64Array, i: number) => Number.isFinite(points[3 * i] + points[3 * i + 1] + points[3 * i + 2]);
export function pointsOf(given: Targets, places: number | null) {
  const points = placed(given), count = points.length / 3;
  if (places === null) {
    const found = points.filter((_, i) => isThere(points, floor(i / 3)));
    atMost(found.length / 3, mostTargets, "targets");
    return bounded({ position: found }).position;
  }
  if (count && count < places) throw `Target has ${plural(count, "item")}, but Places has ${places.toLocaleString("en")}`;
  return bounded({ position: points }).position;
}

export function nearest(targets: Float64Array, x: number, y: number, z: number, deep: boolean) {
  let best = 0, least = Infinity;
  for (let at = 0; at < targets.length; at += 3) {
    const a = targets[at] - x, b = targets[at + 1] - y, c = deep ? targets[at + 2] - z : 0, far = a * a + b * b + c * c;
    if (far < least) least = far, best = at;
  }
  return best;
}

const by = new Float64Array(9);
function rolled(cosine: number, sine: number) {
  by[0] = by[4] = cosine, by[1] = sine, by[3] = -sine, by[8] = 1;
  by[2] = by[5] = by[6] = by[7] = 0;
}

function level(axes: Float64Array, i: number, dx: number, dy: number, share: number) {
  let a = axes[i], b = axes[i + 1];
  if (!a && !b) a = axes[i + 4], b = -axes[i + 3];
  const far = hypot(a, b) * hypot(dx, dy);
  if (!far) return false;
  const cosine = (a * dx + b * dy) / far, sine = (a * dy - b * dx) / far + 0;
  if (share === 1) return rolled(cosine, sine), true;
  const angle = atan2(sine, cosine) * share;
  rolled(cos(angle), sin(angle));
  return true;
}

function eased(share: number) {
  let a = by[5] - by[7], b = by[6] - by[2], c = by[1] - by[3];
  const cosine = (by[0] + by[4] + by[8] - 1) / 2, sine = hypot(a, b, c) / 2, angle = atan2(sine, cosine) * share;
  if (cosine < 0) {
    const k = by[0] > by[4] && by[0] > by[8] ? 0 : by[4] > by[8] ? 1 : 2, turn = k === 0 ? a : k === 1 ? b : c, sign = turn < 0 ? -1 : 1;
    a = sign * (by[k] + by[3 * k]), b = sign * (by[3 + k] + by[3 * k + 1]), c = sign * (by[6 + k] + by[3 * k + 2]);
    if (k === 0) a -= sign * 2 * cosine;
    else if (k === 1) b -= sign * 2 * cosine;
    else c -= sign * 2 * cosine;
  }
  const long = hypot(a, b, c);
  if (!long) return rolled(1, 0);
  a /= long, b /= long, c /= long;
  const s = sin(angle), t = cos(angle), u = 1 - t;
  by[0] = a * a * u + t, by[1] = a * b * u + c * s, by[2] = a * c * u - b * s;
  by[3] = a * b * u - c * s, by[4] = b * b * u + t, by[5] = b * c * u + a * s;
  by[6] = a * c * u + b * s, by[7] = b * c * u - a * s, by[8] = c * c * u + t;
}

function ahead(own: Float64Array, i: number, sides: Float64Array, k: number, dx: number, dy: number, dz: number, share: number) {
  const far = hypot(dx, dy, dz);
  if (!far) return false;
  const x = dx / far, y = dy / far, z = dz / far, flat = hypot(x, z);
  let a = z / flat, b = 0, c = -x / flat;
  if (!(flat > 1e-6)) {
    a = sides[k], b = sides[k + 1], c = sides[k + 2];
    let along = a * x + b * y + c * z, long = hypot(a -= along * x, b -= along * y, c -= along * z);
    if (!(long > 1e-6)) {
      a = own[i + 6], b = own[i + 7], c = own[i + 8], along = a * x + b * y + c * z;
      long = hypot(a -= along * x, b -= along * y, c -= along * z);
    }
    a /= long, b /= long, c /= long;
  }
  sides[k] = a, sides[k + 1] = b, sides[k + 2] = c;
  const u = y * c - z * b, v = z * a - x * c, w = x * b - y * a;
  for (let n = 0; n < 3; n++) {
    const p = own[i + n], q = own[i + 3 + n], r = own[i + 6 + n];
    by[3 * n] = a * p + u * q + x * r, by[3 * n + 1] = b * p + v * q + y * r, by[3 * n + 2] = c * p + w * q + z * r;
  }
  if (share !== 1) eased(share);
  return true;
}

export function faced({ length: all, origin, axes, own }: Stand, { targets, deep, solid, strength, each, sides: before, rows }: Asked): Faced {
  const length = rows?.length ?? all, wide = solid ? 3 : 2, one = typeof strength === "number", none = !targets.length;
  const [x, y, z, at] = [0, 1, 2, 3].map(() => new Float64Array(wide * length));
  const sides = new Float64Array(deep ? 3 * length : 0);
  for (let n = 0; n < length; n++) {
    const i = rows ? rows[n] : n, o = 3 * i, k = 9 * i, to = wide * n;
    const u = origin[o], v = origin[o + 1], w = origin[o + 2];
    if (u !== u) {
      for (let m = 0; m < wide; m++) x[to + m] = y[to + m] = z[to + m] = at[to + m] = NaN;
      continue;
    }
    if (deep) for (let m = 0; m < 3; m++) sides[3 * n + m] = before?.length === 3 * all ? before[o + m] : own[k + m];
    const share = one ? strength : strength[i] || 0, t = none || !share ? 0 : each ? 3 * i : nearest(targets, u, v, w, deep);
    const turned = !none && share !== 0 && isThere(targets, t / 3) && (deep ? ahead(own, k, sides, 3 * n, targets[t] - u, targets[t + 1] - v, targets[t + 2] - w, share) : level(axes, k, targets[t] - u, targets[t + 1] - v, share));
    for (let m = 0; m < wide; m++) {
      at[to + m] = origin[o + m];
      if (turned) {
        x[to + m] = by[m] * axes[k] + by[3 + m] * axes[k + 1] + by[6 + m] * axes[k + 2] + 0;
        y[to + m] = by[m] * axes[k + 3] + by[3 + m] * axes[k + 4] + by[6 + m] * axes[k + 5] + 0;
        z[to + m] = by[m] * axes[k + 6] + by[3 + m] * axes[k + 7] + by[6 + m] * axes[k + 8] + 0;
      } else x[to + m] = axes[k + m], y[to + m] = axes[k + 3 + m], z[to + m] = axes[k + 6 + m];
    }
  }
  return { length, x, y, ...solid && { z }, origin: at, ...deep && { sides } };
}
