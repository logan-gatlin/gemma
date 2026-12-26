import type { Numbers, Vector2, Vector4 } from "@gemma/core";
import { corners, pointAt, ruler, segments, steps, still, straight, tangentAt, type Contour, type Path } from "./knots.ts";

export type Cap = "Flat" | "Round" | "Square";
export type Join = "Sharp" | "Round" | "Cut";
interface Tip { readonly width: number; readonly cap: Cap; readonly join: Join }
export interface Stroke { readonly width: number; readonly dash?: Numbers; readonly offset?: number; readonly cap?: Cap; readonly join?: Join }
interface Way { readonly stations: Vector4[]; readonly plain: boolean; readonly knot: boolean }
const { PI, abs, acos, atan2, ceil, cos, hypot, max, min, sin, tan } = Math;
const miterLimit = 10;

export const penOf = <T extends Omit<Stroke, "width">>({ dash = [], offset = 0, cap = "Flat", join = "Sharp", ...rest }: T) => ({ ...rest, offset, dash, cap, join });

export function dash(path: Path, pattern: Numbers, offset = 0): Path {
  const lengths = (pattern.length % 2 ? [...pattern, ...pattern] : pattern).map(n => max(0, n));
  const period = lengths.reduce((sum, n) => sum + n, 0);
  if (!lengths.some((n, i) => i % 2 && n > 0)) return path;
  return { contours: path.contours.flatMap(contour => cut(contour, lengths, period, offset)) };
}

function cut(contour: Contour, lengths: Numbers, period: number, offset: number): Contour[] {
  const { length, slice } = ruler(contour);
  if (!length || length / period > 1e4) return [contour];
  const dot = 1e-4 * min(period, length), found: [from: number, to: number][] = [];
  for (let start = offset - period * ceil(offset / period); start < length; start += period) {
    let at = start;
    lengths.forEach((n, i) => {
      const from = max(0, n > dot ? at : at + (n - dot) / 2), to = min(length, n > dot ? at + n : at + (n + dot) / 2);
      if (i % 2 === 0 && to > from) found.push([from, to]);
      at += n;
    });
  }
  const first = found[0], last = found[found.length - 1];
  if (contour.closed && first?.[0] === 0 && last[1] === length) {
    if (first === last) return [contour];
    last[1] += first[1];
    found.shift();
  }
  return found.map(([from, to]) => slice(from, to));
}

function walk(s: Numbers, tolerance: number, step: number): Way[] {
  const station = (t: number): Vector4 => {
    const [x, y] = pointAt(s, t), [dx, dy] = tangentAt(s, t);
    return [x, y, dx, dy];
  };
  if (straight(s)) return [{ stations: [station(0), station(1)], plain: true, knot: true }];
  let way = [station(0)];
  const ways = [way], n = steps(s, tolerance), least = cos(step / 2);
  const go = (from: number, a: Vector4, to: number, b: Vector4, depth: number): void => {
    const x = b[0] - a[0], y = b[1] - a[1], length = hypot(x, y);
    if (length && min(a[2] * x + a[3] * y, b[2] * x + b[3] * y) >= least * length) return void way.push(b);
    if (depth && length < Infinity) {
      const middle = (from + to) / 2, m = station(middle);
      go(from, a, middle, m, depth - 1);
      return go(middle, m, to, b, depth - 1);
    }
    way.push([b[0], b[1], a[2], a[3]]);
    ways.push(way = [b, b]);
  };
  for (let i = 1, a = ways[0][0]; i <= n; i++) {
    const b = station(i / n);
    go((i - 1) / n, a, i / n, b, 12);
    a = b;
  }
  return ways.map((stations, i) => ({ stations, plain: false, knot: !i }));
}

export function rings(contour: Contour, { width, cap, join }: Tip, tolerance = 0.1): Vector2[][] {
  const h = width / 2, { closed } = contour;
  if (!(h > 0)) return [];
  const fine = tolerance / 2, step = max(1e-3, 2 * acos(max(0, 1 - min(fine / h, 1))));
  const arc = (x: number, y: number, start: number, sweep: number) => {
    const count = ceil(abs(sweep) / step), points: Vector2[] = [];
    for (let i = 1; i < count; i++) points.push([x + h * cos(start + sweep * i / count), y + h * sin(start + sweep * i / count)]);
    return points;
  };
  const ways = segments(contour).filter(s => !still(s)).flatMap(s => walk(s, fine, step));
  if (!ways.length) {
    if (!contour.knots.length || cap === "Flat") return [];
    const [x, y] = contour.knots[0];
    return [cap === "Round" ? [[x + h, y], ...arc(x, y, 0, 2 * PI)] : [[x - h, y - h], [x + h, y - h], [x + h, y + h], [x - h, y + h]]];
  }
  const tip = ([x, y, dx, dy]: Vector4, side: number): Vector2 => [x - side * dy * h, y + side * dx * h];

  const pieces: { readonly side: number; readonly ends: Vector2[]; readonly pivots: Vector2[] }[] = [];
  function trace({ stations, plain, knot }: Way, side: number) {
    const points: Vector2[] = [], moves: number[] = [];
    let beyond: typeof pieces[number] | null = null;
    for (let i = 1; i < stations.length; i++) {
      const u = stations[i - 1], v = stations[i], p = tip(u, side), q = tip(v, side), x = v[0] - u[0], y = v[1] - u[1];
      const move = ((q[0] - p[0]) * x + (q[1] - p[1]) * y) / (hypot(x, y) || 1);
      if (i === 1 || i === stations.length - 1) moves.push(move);
      if (move >= 0) {
        if (i === 1 || beyond) points.push(p);
        points.push(q);
        beyond = null;
        continue;
      }
      if (!beyond) pieces.push(beyond = { side, ends: [p], pivots: [] });
      const [ax, ay, bx, by] = [p[0] - u[0], p[1] - u[1], q[0] - v[0], q[1] - v[1]], part = (x * by - y * bx) / (ax * by - ay * bx);
      const pivot: Vector2 = [u[0] + part * ax, u[1] + part * ay];
      points.push(pivot), beyond.pivots.push(pivot), beyond.ends.push(q);
    }
    return { points, plain, knot, first: moves[0], last: moves[moves.length - 1], start: stations[0], end: stations[stations.length - 1] };
  }
  type Trace = ReturnType<typeof trace>;
  function turn(one: Trace, two: Trace, side: number): Vector2[] {
    const [x, y, ax, ay] = one.end, [, , bx, by] = two.start, dot = ax * bx + ay * by, sweep = atan2(ax * by - ay * bx, dot);
    if (abs(sweep) * h < fine / 100) {
      if (one.last >= 0 && two.first >= 0) one.points.pop();
      return [];
    }
    const corner = two.knot && dot < 0.9995, scale = side * h / (1 + dot), meet: Vector2 = [x - scale * (ay + by), y + scale * (ax + bx)];
    const round = () => arc(x, y, atan2(side * ax, -side * ay), sweep);
    if (side * sweep > 0) {
      if (tan(abs(sweep) / 2) * h <= min(one.last, two.first) / 2) return one.points.pop(), two.points.shift(), [meet];
      if (!corner) pieces.push({ side, ends: [tip(one.end, side), ...round(), tip(two.start, side)], pivots: [[x, y]] });
      return [[x, y]];
    }
    const miter = corner && join === "Sharp" && 1 + dot >= 2 / miterLimit ** 2;
    const points = miter ? [meet] : !corner || join === "Round" ? round() : [];
    if (one.last < 0) points.unshift(tip(one.end, side));
    if (two.first < 0) points.push(tip(two.start, side));
    if (miter && one.plain) one.points.pop();
    if (miter && two.plain) two.points.shift();
    return points;
  }
  function edge(side: number) {
    const traces = ways.map(way => trace(way, side)), first = traces[0], last = traces[traces.length - 1];
    const between = traces.map((one, i) => i + 1 < traces.length ? turn(one, traces[i + 1], side) : closed ? turn(one, first, side) : []);
    const ring = traces.flatMap(({ points }, i) => [...points, ...between[i]]);
    if (!closed && first.first < 0) ring.unshift(tip(first.start, side));
    if (!closed && last.last < 0) ring.push(tip(last.end, side));
    return ring;
  }
  const finish = ([x, y, dx, dy]: Vector4): Vector2[] => cap === "Round" ? arc(x, y, atan2(-dx, dy), PI)
    : cap === "Square" ? [[x + (dy + dx) * h, y + (dy - dx) * h], [x + (dx - dy) * h, y + (dy + dx) * h]] : [];

  const right = edge(-1), left = edge(1).reverse(), [x, y, dx, dy] = ways[0].stations[0], { stations } = ways[ways.length - 1], end = stations[stations.length - 1];
  const outer = closed ? [right, left] : [[...right, ...finish(end), ...left, ...finish([x, y, -dx, -dy])]];
  return [...outer, ...pieces.map(({ side, ends, pivots }) => side > 0 ? [...ends, ...pivots.reverse()] : [...pivots, ...ends.reverse()])];
}

export function outline(path: Path, stroke: Stroke, tolerance = 0.1): Path {
  const pen = penOf(stroke);
  return { contours: path.contours.flatMap(contour => rings(contour, pen, tolerance)).map(ring => corners(ring, true)) };
}
