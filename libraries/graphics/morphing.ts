import type { Vector2, Vector4 } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { boxOf } from "./drawing.ts";
import { contourOf, flatten, knot, ruler, segments, straight, type Contour, type Knot, type Path, type Side } from "./knots.ts";

const { abs, floor, max } = Math;
const wrap = (n: number) => n - floor(n);
const middle = ([l, b, r, t]: Vector4): Vector2 => [(l + r) / 2, (b + t) / 2];
const mix = (a: number, b: number, t: number) => t === 1 ? b : a + (b - a) * t;
const reverse = ({ closed, knots }: Contour): Contour => ({
  closed, knots: knots.toReversed().map(([x, y, a, b, c, d]) => [x, y, c, d, a, b]),
});

interface Part {
  index: number;
  contour: Contour;
  box: Vector4;
  points: readonly Vector2[];
  area: number;
  winding: number;
  flip: boolean;
  children: Part[];
}

function inside(points: readonly Vector2[], [x, y]: Vector2) {
  let winding = 0;
  for (let i = 0, j = points.length - 1; i < points.length; j = i++) {
    const [a, b] = points[i], [u, v] = points[j];
    if (b > y !== v > y && x < a + (u - a) * (y - b) / (v - b)) winding += b > y ? 1 : -1;
  }
  return winding !== 0;
}

function enclosed(points: readonly Vector2[], edge: readonly Vector2[]) {
  if (!edge.every(point => inside(points, point))) return false;
  const side = ([x, y]: Vector2, [u, v]: Vector2, [a, b]: Vector2) => (u - x) * (b - y) - (v - y) * (a - x);
  for (let i = 0; i < edge.length; i++) {
    const a = edge[i], b = edge[(i + 1) % edge.length];
    for (let j = 0; j < points.length; j++) {
      const p = points[j], q = points[(j + 1) % points.length];
      if (side(a, b, p) * side(a, b, q) < 0 && side(p, q, a) * side(p, q, b) < 0) return false;
    }
  }
  return true;
}

function contains({ box: [l, b, r, t], points, contour }: Part, part: Part) {
  const box = part.box;
  return contour.closed && l <= box[0] && b <= box[1] && r >= box[2] && t >= box[3] && enclosed(points, part.points);
}

const parts = memo((path: Path) => {
  const outer: Part[] = [], all: Part[] = [];
  for (const contour of path.contours) {
    if (!contour?.knots.length) continue;
    const one = { contours: [contour] }, box = boxOf(one);
    const [{ points }] = flatten(one, max(box[2] - box[0], box[3] - box[1], 1) / 1000);
    const area = points.reduce((sum, [x, y], i) => {
      const [u, v] = points[(i + 1) % points.length];
      return sum + x * v - u * y;
    }, 0);
    all.push({ contour, points, box, area, index: all.length, winding: Math.sign(area), flip: area < 0, children: [] });
  }
  const large = all.toSorted((a, b) => abs(b.area) - abs(a.area));
  for (const part of large) {
    const parent = part.contour.closed && large.findLast(other => abs(other.area) > abs(part.area) && contains(other, part));
    if (parent) {
      part.winding += parent.winding;
      part.flip = parent.flip;
      parent.children.push(part);
    } else outer.push(part);
  }
  return outer;
});

function interior(points: readonly Vector2[], box: Vector4, wanted: Vector2, clear?: (point: Vector2) => boolean): Vector2 {
  if (inside(points, wanted)) return wanted;
  const [, b, , t] = box;
  let score = Infinity, best = middle(box), fits = false;
  const rows = Array.from({ length: 17 }, (_, i) => mix(b, t, (i + 0.5) / 17));
  for (const y of [wanted[1], ...rows]) {
    const cuts: number[] = [];
    for (let i = 0; i < points.length; i++) {
      const [x, v] = points[i], [u, w] = points[(i + 1) % points.length];
      if (v > y !== w > y) cuts.push(mix(x, u, (y - v) / (w - v)));
    }
    cuts.sort((a, b) => a - b);
    for (let i = 1; i < cuts.length; i += 2) {
      const x = (cuts[i] + cuts[i - 1]) / 2;
      const distance = Math.hypot(x - wanted[0], y - wanted[1]);
      if (cuts[i] <= cuts[i - 1] || fits && distance >= score) continue;
      const okay = !clear || clear([x, y]);
      if (okay && !fits || okay === fits && distance < score) score = distance, best = [x, y], fits = okay;
    }
  }
  return best;
}

function interpolated(a: Contour, b: Contour, t: number): Contour {
  const knots = a.knots.map((k, i): Knot => {
    const q = b.knots[i];
    return [mix(k[0], q[0], t), mix(k[1], q[1], t), mix(k[2], q[2], t), mix(k[3], q[3], t), mix(k[4], q[4], t), mix(k[5], q[5], t)];
  });
  return { closed: a.closed, knots };
}

function opening(parent: Part, rim: Pair, closing: boolean, wanted: Vector2, hole: Part) {
  if (inside(parent.points, wanted)) return wanted;
  const checks = Array.from({ length: 7 }, (_, i) => {
    const t = (i + 1) / 8;
    const contour = interpolated(rim.a, rim.b, closing ? 1 - t : t);
    const [{ points }] = flatten({ contours: [contour] });
    return ([x, y]: Vector2) => enclosed(points, hole.points.map(([u, v]) => [mix(x, u, t), mix(y, v, t)]));
  });
  return interior(parent.points, parent.box, wanted, point => checks.every(check => check(point)));
}

function contained(hole: Contour, parent: Contour): Contour {
  const [{ points }, { points: edge }] = flatten({ contours: [parent, hole] });
  if (enclosed(points, edge)) return hole;
  const box = boxOf({ contours: [hole] }), [x, y] = middle(box);
  const [u, v] = interior(points, boxOf({ contours: [parent] }), [x, y]);
  const fits = (scale: number) => enclosed(points, edge.map(([a, b]) => [u + (a - x) * scale, v + (b - y) * scale]));
  let low = 0, high = 1;
  if ((x !== u || y !== v) && fits(1)) low = 1;
  else for (let i = 0; i < 14; i++) {
    const mid = (low + high) / 2;
    if (fits(mid)) low = mid;
    else high = mid;
  }
  return { closed: true, knots: hole.knots.map(([a, b, c, d, e, f]) => [u + (a - x) * low, v + (b - y) * low, c * low, d * low, e * low, f * low]) };
}

const track = memo((contour: Contour) => {
  const line = ruler(contour), { knots, closed } = contour, marks = [0];
  let sum = 0;
  for (let i = 1; i < knots.length; i++) {
    sum += ruler({ closed: false, knots: [knots[i - 1], knots[i]] }).length;
    if (line.length) marks.push(sum / line.length);
  }
  const at = (fraction: number) => line.at(fraction * line.length)?.position ?? [knots[0][0], knots[0][1]] as Vector2;
  return { line, marks, closed, at, contour };
});
type Track = ReturnType<typeof track>;
const oriented = (part: Part) => track(part.contour.closed && part.flip ? reverse(part.contour) : part.contour);

const samples = 64;
function aligned(a: Track, b: Track) {
  const points = (line: Track) => Array.from({ length: samples }, (_, i) => line.at(i / samples));
  const left = points(a), right = points(b);
  let offset = 0, least = Infinity;
  const scores: number[] = [];
  for (let j = 0; j < samples; j++) {
    let sum = 0;
    for (let i = 0; i < samples; i++) {
      const [x, y] = left[i], [u, v] = right[(i + j) % samples];
      sum += (x - u) ** 2 + (y - v) ** 2;
    }
    scores.push(sum);
    if (sum < least) offset = j, least = sum;
  }
  const before = scores.at(offset - 1)! - least, after = scores[(offset + 1) % samples] - least;
  const initial = (offset + (before + after ? (before - after) / (2 * (before + after)) : 0)) / samples;
  const trial = b.marks.find(n => abs(n - initial) < 1 / samples);
  if (trial === undefined || !least) return initial;
  const score = left.reduce((sum, [x, y], i) => {
    const [u, v] = b.at(trial + i / samples);
    return sum + (x - u) ** 2 + (y - v) ** 2;
  }, 0);
  return score < least ? trial : initial;
}

function divided({ line, at, closed }: Track, offset: number, marks: number[]): Contour {
  if (!line.length) return { closed, knots: marks.slice(Number(closed)).map(() => knot(at(0))) };
  const sides: Side[] = [];
  for (let i = 1; i < marks.length; i++) {
    const from = (marks[i - 1] + offset) * line.length, to = (marks[i] + offset) * line.length;
    const pieces = segments(line.slice(from, to));
    const span = (s: Side) => Math.hypot(s[6] - s[0], s[7] - s[1], s[2] - s[0], s[3] - s[1], s[4] - s[6], s[5] - s[7]);
    const side = pieces.reduce((a, b) => span(a) >= span(b) ? a : b);
    if (straight(side)) {
      const [x, y, , , , , u, v] = side, dx = (u - x) / 3, dy = (v - y) / 3;
      sides.push([x, y, x + dx, y + dy, u - dx, v - dy, u, v]);
    } else sides.push(side);
  }
  return contourOf(sides, closed);
}

const divisions = Array.from({ length: 16 }, (_, i) => i / 16);
function matched(a: Track, b: Track, start: number, end: number) {
  const shifted = (line: Track, offset: number) => line.marks.map(n => wrap(n - offset));
  const marks = [...divisions, ...shifted(a, start), ...shifted(b, end)].sort((a, b) => a - b)
    .filter((n, i, all) => n < 1 - 1e-9 && (!i || n - all[i - 1] > 1e-9));
  marks.push(1);
  return { a: divided(a, start, marks), b: divided(b, end, marks) };
}

interface Pair { a: Contour; b: Contour; source?: Part; target?: Part; parent?: number }
interface Grip { from: Contour; to: Contour; start: number; end: number }

function distance(a: Part, b: Part) {
  const [x, y] = middle(a.box), [u, v] = middle(b.box);
  const span = ({ box }: Part, i: number) => box[i + 2] - box[i];
  const shape = (i: number) => (span(a, i) - span(b, i)) ** 2;
  return (x - u) ** 2 + (y - v) ** 2 + 0.2 * (shape(0) + shape(1)) + 0.1 * (Math.sqrt(abs(a.area)) - Math.sqrt(abs(b.area))) ** 2;
}

function partners(left: Part[], right: Part[], previous: Map<number, number>) {
  const paired = new Map<Part, Part>(), free = new Set(right);
  const fits = (a: Part, b: Part) => a.contour.closed === b.contour.closed && (!a.contour.closed || !a.winding === !b.winding);
  const take = (a: Part, b: Part) => { paired.set(a, b); free.delete(b); };
  for (const a of left) {
    const last = previous.get(a.index);
    if (last === undefined) continue;
    const b = right.find(part => part.index === last);
    if (b && free.has(b) && fits(a, b)) take(a, b);
  }
  const rest = left.filter(a => !paired.has(a)), swap = rest.length > free.size;
  const choices = new Set(swap ? rest : free);
  for (const a of swap ? [...free] : rest) {
    let cost = Infinity, best: Part | undefined;
    for (const b of choices) if (fits(a, b)) {
      const price = distance(a, b);
      if (price < cost) cost = price, best = b;
    }
    if (best) {
      choices.delete(best);
      if (swap) take(best, a);
      else take(a, best);
    }
  }
  const result: [Part | undefined, Part | undefined][] = left.toSorted((a, b) => a.index - b.index).map(a => [a, paired.get(a)]);
  for (const b of free) result.push([undefined, b]);
  return result;
}

export function match(from: Path, to: Path, first: number, last: number | null, previous: Pair[] = []) {
  const pairs: Pair[] = [], held = new Map<number, number>();
  if (previous.filter(pair => pair.source).length === from.contours.length && previous.filter(pair => pair.target).length === to.contours.length) {
    for (const { source, target } of previous) if (source && target) held.set(source.index, target.index);
  }
  let grip: Grip | undefined;
  function join(left: Part[], right: Part[], source: Vector4, target: Vector4, parent?: number) {
    const paired = partners(left, right, held);
    if (parent === undefined && left.length && right.length && !paired.some(([a, b]) => a && b)) throw "Match open paths to open paths and closed shapes to closed shapes";
    for (const [a, b] of paired) {
      const index = pairs.length;
      if (!a || !b) {
        const own = (a ?? b)!, full = oriented(own).contour, [x, y] = middle(own.box);
        const [l, d, r, t] = a ? source : target, [u, v, w, h] = a ? target : source;
        const wanted: Vector2 = [mix(u, w, r === l ? 0.5 : (x - l) / (r - l)), mix(v, h, t === d ? 0.5 : (y - d) / (t - d))];
        const other = parent === undefined ? undefined : a ? pairs[parent].target : pairs[parent].source;
        const hole = !own.winding && other;
        const seed = knot(hole ? opening(hole, pairs[parent!], !!a, wanted, own) : wanted);
        const dot = { closed: full.closed, knots: full.knots.map(() => seed) };
        pairs.push({ a: a ? full : dot, b: b ? full : dot, source: a, target: b, parent: hole ? parent : undefined });
        const point: Vector4 = [seed[0], seed[1], seed[0], seed[1]];
        join(a?.children ?? [], b?.children ?? [], a?.box ?? point, b?.box ?? point, index);
        continue;
      }
      const start = oriented(a);
      let end = oriented(b);
      if (!start.closed) {
        const [x, y] = start.at(0), [u, v] = start.at(1), [p, q] = end.at(0), [r, s] = end.at(1);
        if ((u - x) * (r - p) + (v - y) * (s - q) < 0) end = track(reverse(end.contour));
      }
      const manual = start.closed && !grip && !!start.line.length && !!end.line.length;
      const at = manual ? wrap(first) : 0;
      const next = start.closed ? wrap(manual && last != null ? last : aligned(start, end)) : 0;
      if (manual) grip = { from: start.contour, to: end.contour, start: at, end: next };
      pairs.push({ ...matched(start, end, at, next), source: a, target: b });
      join(a.children, b.children, a.box, b.box, index);
    }
  }
  join(parts(from), parts(to), boxOf(from), boxOf(to));
  return { pairs, grip };
}

export function between(pairs: Pair[], t: number): Path {
  if (t === 0 || t === 1) {
    const parts = pairs.flatMap(pair => (t ? pair.target : pair.source) ?? []);
    return { contours: parts.sort((a, b) => a.index - b.index).map(part => part.contour) };
  }
  const contours: Contour[] = [];
  for (const { a, b, parent } of pairs) {
    const contour = interpolated(a, b, t);
    contours.push(parent === undefined ? contour : contained(contour, contours[parent]));
  }
  return { contours };
}
