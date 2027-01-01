import type { Vector2 } from "@gemma/core";
import { corners, pointAt, segments, type Contour, type Knot, type Path } from "./knots.ts";

interface Shape { readonly position?: Vector2; readonly width: number; readonly height: number }
type Line = readonly [number, number, number];
const { PI, abs, atan2, cos, hypot, max, min, sin, tan } = Math;
const arm = (angle: number) => 4 / 3 * tan(angle / 4);
const alone = (contour: Contour): Path => ({ contours: [contour] });

export const together = (paths: readonly Path[]): Path => ({ contours: paths.flatMap(path => path.contours) });
export const polyline = (points: readonly Vector2[], closed?: boolean) => alone(corners(points, closed));

function corner(previous: Vector2, [x, y]: Vector2, next: Vector2, radius: number): Knot[] {
  const toward = ([px, py]: Vector2) => {
    const dx = px - x, dy = py - y, length = hypot(dx, dy);
    return { length, x: length ? dx / length : 0, y: length ? dy / length : 0 };
  };
  const back = toward(previous), on = toward(next);
  const turn = abs(atan2(back.y * on.x - back.x * on.y, -back.x * on.x - back.y * on.y));
  const cut = min(radius * tan(turn / 2), back.length / 2, on.length / 2);
  if (!(cut > 0) || turn > PI - 1e-6) return [[x, y, 0, 0, 0, 0]];
  const reach = cut - arm(turn) * cut / tan(turn / 2);
  const start: Vector2 = [x + back.x * cut, y + back.y * cut], end: Vector2 = [x + on.x * cut, y + on.y * cut];
  return [
    [...start, 0, 0, x + back.x * reach - start[0], y + back.y * reach - start[1]],
    [...end, x + on.x * reach - end[0], y + on.y * reach - end[1], 0, 0],
  ];
}

function rounded(points: readonly Vector2[], radius = 0): Contour {
  if (!(radius > 0)) return corners(points, true);
  const n = points.length, knots = points.flatMap((point, i) => corner(points[(i + n - 1) % n], point, points[(i + 1) % n], radius));
  const scale = min(radius, points.reduce((size, [x, y]) => max(size, abs(x), abs(y)), 0));

  const near = (a: Knot, b: Knot) => hypot(a[0] - b[0], a[1] - b[1]) < 1e-9 * (abs(a[0]) + abs(a[1]) + scale);
  const kept: Knot[] = [];
  for (const knot of knots) {
    const last = kept.at(-1);
    if (last && near(last, knot)) kept[kept.length - 1] = [last[0], last[1], last[2], last[3], knot[4], knot[5]];
    else kept.push(knot);
  }
  const first = kept[0], last = kept[kept.length - 1];
  if (kept.length > 1 && near(first, last)) {
    kept.pop();
    kept[0] = [first[0], first[1], last[2], last[3], first[4], first[5]];
  }
  return { closed: true, knots: kept };
}

export const line = ({ position: [x, y] = [0, 0], width, height }: Shape) =>
  polyline([[x - width / 2, y - height / 2], [x + width / 2, y + height / 2]]);

export function rectangle({ position: [x, y] = [0, 0], width, height, cornerRadius = 0 }: Shape & { readonly cornerRadius?: number }) {
  const w = abs(width) / 2, h = abs(height) / 2;
  return alone(rounded([[x + w, y + h], [x - w, y + h], [x - w, y - h], [x + w, y - h]], cornerRadius));
}

export function ellipse({ position: [x, y] = [0, 0], width, height }: Shape) {
  const w = abs(width) / 2, h = abs(height) / 2, a = w * arm(PI / 2), b = h * arm(PI / 2);
  return alone({
    closed: true,
    knots: [[x + w, y, 0, -b, 0, b], [x, y + h, a, 0, -a, 0], [x - w, y, 0, b, 0, -b], [x, y - h, -a, 0, a, 0]],
  });
}

export const maxSides = 1000;
export function polygon({ position: [x, y] = [0, 0], width, height, sides, cornerRadius = 0 }: Shape & { readonly sides: number; readonly cornerRadius?: number }) {
  const w = abs(width) / 2, h = abs(height) / 2, n = max(3, min(maxSides, Math.floor(sides)));
  return alone(rounded(Array.from({ length: n }, (_, i) => {
    const angle = PI / 2 + 2 * PI * i / n;
    return [x + w * cos(angle), y + h * sin(angle)];
  }), cornerRadius));
}

interface Star extends Shape { readonly points: number; readonly cutDepth: number; readonly cornerRadius: number }
export const deepest = 0.99;
export function starFrame({ position: [x, y] = [0, 0], width, height, points, cornerRadius }: Omit<Star, "cutDepth">) {
  const count = max(3, min(maxSides, Math.floor(points))), step = PI / count;
  const point = (i: number, depth: number): Vector2 => {
    const distance = i % 2 ? cos(step) * (1 - min(deepest, max(0, depth))) : 1;
    return [x - abs(width) / 2 * distance * sin(step * i), y + abs(height) / 2 * distance * cos(step * i)];
  };
  const notch = (depth: number) => {
    const i = 2 * Math.floor(count / 4) + 1, inner = point(i, depth);
    const knots = corner(point(i - 1, depth), inner, point(i + 1, depth), cornerRadius);
    return knots.length === 1 ? inner : pointAt(segments({ closed: false, knots })[0], 0.5);
  };
  return { point, count, notch };
}

export function star(shape: Star) {
  const { point, count } = starFrame(shape);
  return alone(rounded(Array.from({ length: count * 2 }, (_, i) => point(i, shape.cutDepth)), shape.cornerRadius));
}

export function through(points: readonly Vector2[], closed = false, handles: readonly (readonly [Vector2 | null, Vector2 | null] | null)[] = []): Path {
  const n = points.length, none: Vector2 = [0, 0];
  const at = (i: number): Vector2 | undefined => closed ? points[(i + n) % n] : points[i];
  const toward = (a: Vector2, b: Vector2): Line | null => {
    const dx = b[0] - a[0], dy = b[1] - a[1], length = hypot(dx, dy);
    return length ? [dx / length, dy / length, length] : null;
  };
  const reach = ([x, y]: Vector2 | Line, side: Line): Vector2 => {
    const length = 2 * side[2] / (3 * (1 + max(0, x * side[0] + y * side[1])));
    return [x * length, y * length];
  };
  const back = ([x, y]: Vector2 | Line): Vector2 => [-x, -y];
  const knots = points.map((point, i): [number, number, Vector2, Vector2] => {
    const [into, out] = handles[i] ?? [null, null];
    const past = at(i - 1), next = at(i + 1), before = past && toward(past, point), after = next && toward(point, next);
    const turn = before && after && toward(none, [before[0] + after[0], before[1] + after[1]]);
    return [...point, into ?? (turn ? back(reach(turn, before)) : none), out ?? (turn ? reach(turn, after) : none)];
  });
  const end = (i: number, next: number, own: 2 | 3, far: 2 | 3) => {
    if (closed || n < 2 || handles[i]?.[own - 2]) return;
    const side = toward(points[i], points[next]), turn = toward(none, back(knots[next][far]));
    if (!side || !turn) return;
    const along = turn[0] * side[0] + turn[1] * side[1];
    const mirrored: Vector2 = [2 * along * side[0] - turn[0], 2 * along * side[1] - turn[1]];
    knots[i][own] = reach(mirrored, side);
  };
  end(0, 1, 3, 2);
  end(n - 1, n - 2, 2, 3);
  return alone({ closed, knots: knots.map(([x, y, into, out]) => [x, y, ...into, ...out]) });
}
