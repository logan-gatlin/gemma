import { array, boolean, struct, vector, type Numbers, type ValueOf, type Vector, type Vector2, type Vector4 } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";

const shape = struct({ contours: array(struct({ closed: boolean(), knots: array(vector(6)) })) }, "path"), type: typeof shape = { ...shape, type: "path" };
export const path = () => type;
export type Path = ValueOf<typeof type>;
export type Contour = Path["contours"][number];
export type Knot = Contour["knots"][number];
export type Matrix = Vector<6>;
export type Side = Numbers;

const { abs, ceil, floor, hypot, max, min, sqrt } = Math;
const mix = (a: number, b: number, t: number) => t === 1 ? b : a + (b - a) * t;

export const knot = ([x, y]: Numbers, into: Vector2 = [0, 0], out: Vector2 = [0, 0]): Knot => [x, y, ...into, ...out];
export const corners = (points: readonly Numbers[], closed = false): Contour => ({ closed, knots: points.map(point => knot(point)) });

export function segments({ closed, knots }: Contour) {
  const n = knots.length, sides: Side[] = [];
  for (let i = 0; i < (closed ? n : n - 1); i++) {
    const a = knots[i], b = knots[(i + 1) % n];
    sides.push([a[0], a[1], a[0] + a[4], a[1] + a[5], b[0] + b[2], b[1] + b[3], b[0], b[1]]);
  }
  return sides;
}

export const straight = (s: Side) => s[0] === s[2] && s[1] === s[3] && s[4] === s[6] && s[5] === s[7];
export const still = (s: Side) => s.every((n, i) => n === s[i % 2]);

export function pointAt(s: Side, t: number): [number, number] {
  if (straight(s)) return [mix(s[0], s[6], t), mix(s[1], s[7], t)];
  const u = 1 - t, a = u * u * u, b = 3 * u * u * t, c = 3 * u * t * t, d = t * t * t;
  return [a * s[0] + b * s[2] + c * s[4] + d * s[6], a * s[1] + b * s[3] + c * s[5] + d * s[7]];
}

function velocity(s: Side, t: number): [number, number] {
  if (straight(s)) return [s[6] - s[0], s[7] - s[1]];
  const u = 1 - t, a = 3 * u * u, b = 6 * u * t, c = 3 * t * t;
  return [
    a * (s[2] - s[0]) + b * (s[4] - s[2]) + c * (s[6] - s[4]),
    a * (s[3] - s[1]) + b * (s[5] - s[3]) + c * (s[7] - s[5]),
  ];
}

export function tangentAt(s: Side, t: number): [number, number] {
  const size = (i: number) => abs(s[i] - s[0]) + abs(s[i + 1] - s[1]), least = 1e-9 * max(size(2), size(4), size(6));
  let [x, y] = velocity(s, t), speed = hypot(x, y);
  if (!(speed > least)) {
    const sign = t < 1 ? 1 : -1, bend = (i: number) => sign * mix(s[i] - 2 * s[i + 2] + s[i + 4], s[i + 2] - 2 * s[i + 4] + s[i + 6], t);
    x = bend(0), y = bend(1), speed = hypot(x, y);
  }
  if (!(speed > least)) x = s[6] - s[0], y = s[7] - s[1], speed = hypot(x, y);
  return speed > least ? [x / speed, y / speed] : [1, 0];
}

export function split(s: Side, t: number): [Side, Side] {
  if (straight(s)) {
    const [x, y] = pointAt(s, t);
    return [[s[0], s[1], s[0], s[1], x, y, x, y], [x, y, x, y, s[6], s[7], s[6], s[7]]];
  }
  const left = [s[0], s[1]], right = [s[6], s[7]];
  let points = s;
  for (let count = 3; count; count--) {
    const next: number[] = [];
    for (let i = 0; i < 2 * count; i++) next.push(mix(points[i], points[i + 2], t));
    left.push(next[0], next[1]);
    right.unshift(next[2 * count - 2], next[2 * count - 1]);
    points = next;
  }
  return [left, right];
}

export function contourOf(sides: readonly Side[], closed = false): Contour {
  const knots = sides.map((s, i): Knot => {
    const before = sides[i - 1] ?? (closed ? sides.at(-1) : null), into: Vector2 = before ? [before[4] - before[6], before[5] - before[7]] : [0, 0];
    return [s[0], s[1], ...into, s[2] - s[0], s[3] - s[1]];
  });
  const last = sides.at(-1);
  if (last && !closed) knots.push([last[6], last[7], last[4] - last[6], last[5] - last[7], 0, 0]);
  return { closed, knots };
}

export function bounds({ contours }: Path): Vector4 | null {
  let left = Infinity, bottom = Infinity, right = -Infinity, top = -Infinity;
  const include = (x: number, y: number) => {
    left = min(left, x), right = max(right, x), bottom = min(bottom, y), top = max(top, y);
  };
  for (const contour of contours) {
    if (!contour) continue;
    const { closed, knots } = contour, count = knots.length;
    for (const knot of knots) include(knot[0], knot[1]);
    for (let i = 0; i < (closed ? count : count - 1); i++) {
      const from = knots[i], to = knots[(i + 1) % count];
      const x1 = from[0] + from[4], y1 = from[1] + from[5], x2 = to[0] + to[2], y2 = to[1] + to[3];
      if (min(x1, x2) >= left && max(x1, x2) <= right && min(y1, y2) >= bottom && max(y1, y2) <= top) continue;
      const s = [from[0], from[1], x1, y1, x2, y2, to[0], to[1]];
      if (straight(s)) continue;
      for (const axis of [0, 1]) {
        const [p0, p1, p2, p3] = [s[axis], s[axis + 2], s[axis + 4], s[axis + 6]];
        const a = p3 - p0 + 3 * (p1 - p2), b = 2 * (p0 - 2 * p1 + p2), c = p1 - p0;
        const root = sqrt(b * b - 4 * a * c), q = -(b + (b < 0 ? -root : root)) / 2;
        for (const t of [q / a, c / q]) if (t > 0 && t < 1) include(...pointAt(s, t));
      }
    }
  }
  return left <= right ? [left, bottom, right, top] : null;
}

export function mapped({ contours }: Path, [a, b, c, d, e, f]: Matrix): Path {
  return {
    contours: contours.filter(Boolean).map(({ closed, knots }) => ({
      closed,
      knots: knots.map(([x, y, ix, iy, ox, oy]): Knot => [
        a * x + c * y + e, b * x + d * y + f, a * ix + c * iy, b * ix + d * iy, a * ox + c * oy, b * ox + d * oy,
      ]),
    })),
  };
}

export function steps(s: Side, tolerance: number) {
  if (straight(s)) return 1;
  const bend = max(hypot(s[0] - 2 * s[2] + s[4], s[1] - 2 * s[3] + s[5]), hypot(s[2] - 2 * s[4] + s[6], s[3] - 2 * s[5] + s[7]));
  return max(1, min(1000, ceil(sqrt(0.75 * bend / tolerance))));
}

export function flatten({ contours }: Path, tolerance = 0.1) {
  return contours.filter(Boolean).map(({ closed, knots }) => {
    const count = knots.length, points: Vector2[] = count ? [[knots[0][0], knots[0][1]]] : [];
    for (let k = 0; k < (closed ? count : count - 1); k++) {
      const a = knots[k], b = knots[(k + 1) % count];
      if (a[4] || a[5] || b[2] || b[3]) {
        const s = [a[0], a[1], a[0] + a[4], a[1] + a[5], b[0] + b[2], b[1] + b[3], b[0], b[1]], n = steps(s, tolerance);
        for (let i = 1; i < n; i++) points.push(pointAt(s, i / n));
      }
      points.push([b[0], b[1]]);
    }
    if (closed && points.length > 1) points.pop();
    return { closed, points };
  });
}

export function nearest(contour: Contour, [x, y]: Vector2) {
  let best = null as { readonly side: number; readonly t: number; readonly distance: number; readonly position: Vector2 } | null;
  segments(contour).forEach((s, side) => {
    const n = straight(s) ? 1 : 24, off = (t: number) => {
      const [px, py] = pointAt(s, t);
      return hypot(px - x, py - y);
    };
    const consider = (t: number) => {
      const distance = off(t);
      if (!best || distance < best.distance) best = { side, t, distance, position: pointAt(s, t) };
    };
    if (n === 1) {
      const dx = s[6] - s[0], dy = s[7] - s[1], square = dx * dx + dy * dy;
      return consider(square ? clamp(((x - s[0]) * dx + (y - s[1]) * dy) / square) : 0);
    }
    let start = 0;
    for (let i = 1; i <= n; i++) if (off(i / n) < off(start / n)) start = i;
    let low = max(0, start - 1) / n, high = min(n, start + 1) / n;
    for (let i = 0; i < 30; i++) {
      const a = mix(low, high, 1 / 3), b = mix(low, high, 2 / 3);
      if (off(a) < off(b)) high = b;
      else low = a;
    }
    consider((low + high) / 2);
  });
  return best;
}

const pieces = 16;
const samples = [[0.5, 4 / 9], [0.5 - sqrt(0.15), 5 / 18], [0.5 + sqrt(0.15), 5 / 18]];
function lengthOf(s: Side, from: number, to: number) {
  let sum = 0;
  for (const [at, weight] of samples) sum += weight * hypot(...velocity(s, mix(from, to, at)));
  return sum * (to - from);
}

const rates = Array.from({ length: pieces }, (_, i) => samples.map(([at, weight]) => {
  const t = mix(i / pieces, (i + 1) / pieces, at), u = 1 - t;
  return [3 * u * u, 6 * u * t, 3 * t * t, weight];
})).flat(2);
function marksOf(s: Side) {
  const ruler = [0], ax = s[2] - s[0], ay = s[3] - s[1], bx = s[4] - s[2], by = s[5] - s[3], cx = s[6] - s[4], cy = s[7] - s[5];
  for (let i = 0, k = 0; i < pieces; i++) {
    let sum = 0;
    for (const end = k + 4 * samples.length; k < end; k += 4) {
      const a = rates[k], b = rates[k + 1], c = rates[k + 2];
      sum += rates[k + 3] * hypot(a * ax + b * bx + c * cx, a * ay + b * by + c * cy);
    }
    ruler.push(ruler[i] + sum * (1 / pieces));
  }
  return ruler;
}

export function ruler(contour: Contour) {
  const sides = segments(contour);
  const rulers = sides.map(s => {
    if (straight(s)) return [0, hypot(s[6] - s[0], s[7] - s[1])];
    return marksOf(s);
  });
  let length = 0;
  const marks = [0, ...rulers.map(ruler => length += ruler[ruler.length - 1])], closed = contour.closed && length > 0;

  function find(distance: number, ending: boolean): [side: number, t: number] {
    let low = 0, high = sides.length - 1;
    while (low < high) {
      const middle = (low + high + 1) >> 1;
      if (ending ? marks[middle] < distance : marks[middle] <= distance) low = middle;
      else high = middle - 1;
    }
    const s = sides[low], ruler = rulers[low], at = distance - marks[low];
    if (ruler.length === 2) return [low, ruler[1] ? min(1, at / ruler[1]) : 0];
    let i = 0;
    while (i < pieces - 1 && ruler[i + 1] <= at) i++;
    const from = i / pieces, to = (i + 1) / pieces, span = ruler[i + 1] - ruler[i];
    let t = span ? mix(from, to, min(1, (at - ruler[i]) / span)) : from;
    for (let turn = 0, step = 1; turn < 3 || turn < 20 && abs(step) > 1e-9; turn++) {
      const speed = hypot(...velocity(s, t));
      if (!speed) break;
      step = (ruler[i] + lengthOf(s, from, t) - at) / speed;
      t = max(from, min(to, t - step));
    }
    return [low, t];
  }

  function run(from: number, to: number) {
    const [i, t] = find(from, false), [j, u] = find(to, true);
    if (i === j) return [split(split(sides[i], u)[0], u ? t / u : 0)[1]];
    return [split(sides[i], t)[1], ...sides.slice(i + 1, j), split(sides[j], u)[0]];
  }

  return {
    length,
    at(distance: number) {
      if (!sides.length) return null;
      const at = closed ? distance - length * floor(distance / length) : max(0, min(length, distance));
      const [i, t] = find(at, !closed && at === length);
      return { position: pointAt(sides[i], t), tangent: tangentAt(sides[i], t) };
    },
    slice(from: number, to: number) {
      if (!closed) from = max(0, from), to = min(length, to);
      if (!sides.length || !(to > from)) return { closed: false, knots: [] };
      if (!closed) return contourOf(run(from, to));
      const lap = length * floor(from / length);
      from -= lap, to = min(to - lap, from + length);
      return contourOf(to <= length ? run(from, to) : [...run(from, length), ...run(0, to - length)]);
    },
  };
}
