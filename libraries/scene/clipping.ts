import type { Numbers, Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { contourOf, corners, segments, split, straight, type Contour, type Side } from "@gemma/graphics/knots.ts";

export type Line = Vector3;
const { abs, hypot, max, min, round, sqrt } = Math;

export function line(a: Vector2, b: Vector2): Line | null {
  const x = b[0] - a[0], y = b[1] - a[1], length = hypot(x, y);
  return length > 0 ? [-y / length, x / length, (y * a[0] - x * a[1]) / length] : null;
}
export const off = (line: Line, point: Numbers) => line[0] * point[0] + line[1] * point[1] + line[2];
export const flipped = ([x, y, c]: Line): Line => [-x, -y, -c];
export const beside = (lines: readonly Line[]) => lines.map(line => (point: Numbers) => off(line, point));

export function crop<P extends Numbers>(points: readonly P[], sides: readonly ((point: P) => number)[]) {
  for (const side of sides) {
    const kept: P[] = [], away = points.map(point => side(point));
    for (let i = 0; i < points.length; i++) {
      const next = i + 1 < points.length ? i + 1 : 0, a = points[i], b = points[next], part = away[i] / (away[i] - away[next]);
      if (away[i] >= 0) kept.push(a);
      if (away[i] < 0 !== away[next] < 0) kept.push(vectors.mix(a, b, part) as P);
    }
    points = kept;
  }
  return points;
}

export const area = (points: readonly Numbers[]) => points.reduce((sum, [x, y], i) => {
  const [px, py] = points[(i || points.length) - 1];
  return sum + (px * y - x * py) / 2;
}, 0);

function changes([a, b, c, d]: Numbers) {
  const value = (t: number) => {
    const u = 1 - t;
    return u * u * u * a + 3 * u * t * (u * b + t * c) + t * t * t * d;
  };
  const p = d - a + 3 * (b - c), q = 2 * (a - 2 * b + c), r = b - a;
  const root = sqrt(q * q - 4 * p * r), k = -(q + (q < 0 ? -root : root)) / 2;
  const marks = [0, ...[k / p, r / k].filter(t => t > 0 && t < 1).sort((a, b) => a - b), 1];
  return marks.slice(1).flatMap((to, i) => {
    let from = marks[i];
    const start = value(from) > 0;
    if (start === value(to) > 0) return [];
    for (let turn = 0; turn < 52; turn++) {
      const middle = (from + to) / 2;
      if (value(middle) > 0 === start) from = middle;
      else to = middle;
    }
    return [(from + to) / 2].filter(t => t > 0 && t < 1);
  });
}

function inner(side: Side, line: Line): readonly Side[] {
  const at = [0, 2, 4, 6].map(i => off(line, [side[i], side[i + 1]]));
  if (min(...at) >= 0) return [side];
  if (max(...at) <= 0) return [];
  if (straight(side)) return [split(side, at[0] / (at[0] - at[3]))[at[0] > 0 ? 0 : 1]];
  const parts: Side[] = [];
  let rest = side, from = 0;
  for (const t of [...changes(at), 1]) {
    const [part, next] = t < 1 ? split(rest, (t - from) / (1 - from)) : [rest, rest];
    const [, , , , , , x, y] = split(part, 0.5)[0];
    if (off(line, [x, y]) > 0) parts.push(part);
    rest = next, from = t;
  }
  return parts;
}

function trim(contour: Contour, line: Line, slack: number): Contour | null {
  const [nx, ny, c] = line;
  let least = Infinity, most = -Infinity, bent = false;
  for (const knot of contour.knots) {
    const at = nx * knot[0] + ny * knot[1] + c, back = nx * knot[2] + ny * knot[3], on = nx * knot[4] + ny * knot[5];
    least = min(least, at, at + back, at + on), most = max(most, at, at + back, at + on);
    bent ||= !!(knot[2] || knot[3] || knot[4] || knot[5]);
  }
  if (least >= -slack) return contour;
  if (most <= slack) return null;
  if (!bent) return { closed: true, knots: crop(contour.knots, beside([line])) };
  const sides: Side[] = [], follow = (a: Side, b: Side) => {
    if (a[6] !== b[0] || a[7] !== b[1]) sides.push([a[6], a[7], a[6], a[7], b[0], b[1], b[0], b[1]]);
  };
  for (const side of segments(contour)) for (const part of inner(side, line)) {
    if (sides.length) follow(sides[sides.length - 1], part);
    sides.push(part);
  }
  if (!sides.length) return null;
  follow(sides[sides.length - 1], sides[0]);
  return contourOf(sides, true);
}

export function cut(contours: readonly Contour[], shape: readonly Vector2[], slack: number) {
  const lines = shape.map((a, i) => line(a, shape[(i + 1) % shape.length])).filter(line => line !== null);
  let [left, bottom, right, top] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const { knots } of contours) for (const [x, y, ix, iy, ox, oy] of knots) {
    left = min(left, x, x + ix, x + ox), right = max(right, x, x + ix, x + ox);
    bottom = min(bottom, y, y + iy, y + oy), top = max(top, y, y + iy, y + oy);
  }
  const box = [[left, bottom], [right, bottom], [right, top], [left, top]];
  const near = lines.filter(line => box.some(corner => off(line, corner) < -slack));
  if (!near.length) return contours;
  if (near.some(line => box.every(corner => off(line, corner) <= slack))) return [];
  const onFrame = ({ knots }: Contour) => knots.every((a, i) => {
    const b = knots[(i + 1) % knots.length];
    return !(a[2] || a[3] || a[4] || a[5]) && lines.some(line => abs(off(line, a)) <= slack && abs(off(line, b)) <= slack);
  });
  const kept: Contour[] = [], whole = area(shape);
  let around = 0;
  for (const contour of contours) {
    let rest: Contour | null = contour;
    for (const line of near) if (!(rest = trim(rest, line, slack))) break;
    if (!rest) continue;
    if (rest !== contour && onFrame(rest)) around += round(area(rest.knots) / whole);
    else kept.push(rest);
  }
  const frame = around > 0 ? shape : shape.toReversed();
  for (let i = 0; i < abs(around); i++) kept.push(corners(frame, true));
  return kept;
}
