import type { Pull, Size, Vector2, View } from "@gemma/core";
import { moved, type Pen } from "@gemma/ui";
import type { Contour, Path } from "./knots.ts";

export interface Rail { readonly length: number; readonly ring: boolean; at(distance: number): { readonly position: Vector2; readonly tangent: Vector2 } }
type Lay = (color: string, wide: number, down?: number) => void;
const { abs, ceil, hypot, max, min, round } = Math;

function pull({ length, ring, at }: Rail, from: number, now: number, [dx, dy]: Vector2, scale: number) {
  const [x, y] = at(from * length).position, target = [x + dx / scale, y - dy / scale];
  const gap = (distance: number) => {
    const [px, py] = at(distance).position;
    return hypot(px - target[0], py - target[1]);
  };
  const steps = max(32, min(800, ceil(length * scale / 2)));
  const gaps = Array.from({ length: steps + 1 }, (_, i) => gap(length * i / steps));
  let best = 0, least = Infinity;
  gaps.forEach((value, i) => {
    if (value > gaps[i - 1] || value > gaps[i + 1]) return;
    const way = abs(i / steps - now), away = ring ? min(way % 1, 1 - way % 1) : way;
    if (value + 0.04 * length * away < least) best = i, least = value + 0.04 * length * away;
  });
  let low = length * max(0, best - 1) / steps, high = length * min(steps, best + 1) / steps;
  for (let i = 0; i < 40; i++) {
    const a = low + (high - low) / 3, b = high - (high - low) / 3;
    if (gap(a) < gap(b)) high = b;
    else low = a;
  }
  const [found] = [(low + high) / 2, low, high].sort((a, b) => gap(a) - gap(b)), share = found / length;
  return ring ? share + round(now - share) : share;
}

export function rider(line: Rail, from: number, scale: number, offset = 0) {
  const unit = 1 / (line.length * scale);
  let now = from;
  return ({ dx, dy }: Pull) => {
    now = pull(line, from, now, [dx, dy], scale);
    return moved(0, (now - offset) / unit, unit, { stops: 1 });
  };
}

export const neat = (value: number) => round(value * 1e6) / 1e6 + 0;

export function stand({ length, at }: Rail, fraction: number, side: number, view: View): { readonly place: Vector2; readonly along: Vector2 } {
  const { position, tangent: [x, y] } = at(fraction * length + side * 1e-6 * length);
  return { place: view.at(position), along: [x, -y] };
}
export const inside = ([x, y]: Vector2, { width, height }: Size, rim = 8) => x > -rim && x < width + rim && y > -rim && y < height + rim;

const ivory = "#fffef5", mint = "#78eacd";
const spot = ([x, y]: Vector2, [ux, uy]: Vector2) => (along: number, aside: number, down = 0) => `${x + along * ux - aside * uy} ${y + along * uy + aside * ux + down}`;

function bar(lay: Lay, wide: number, locked: boolean) {
  if (locked) return lay("#0c1517", wide), lay(mint, wide - 1.8), lay("#17302f", wide - 4.2), mint;
  lay("#0b101338", wide, 1.8);
  lay("#0f1416", wide);
  lay("#2a3337", wide - 1.8);
  lay("#66737a", wide * 0.32, -wide * 0.22);
  return ivory;
}
export function carriage(p: Pen, place: Vector2, way: Vector2, locked: boolean) {
  const at = spot(place, way);
  return bar((color, wide, down) => p.path(`M${at(-7.5, 0, down)}L${at(7.5, 0, down)}`, { stroke: color, width: wide }), 13, locked);
}
export function bracket(p: Pen, place: Vector2, way: Vector2, locked: boolean) {
  const at = spot(place, way);
  bar((color, wide, down) => p.path(`M${at(4, -11, down)}L${at(-3, -11, down)}L${at(-3, 11, down)}L${at(4, 11, down)}`, { stroke: color, width: wide }), 6, locked);
}
export function chevron(p: Pen, place: Vector2, way: Vector2, along: number, color: string) {
  const at = spot(place, way);
  p.path(`M${at(along - 1.5, 3)}L${at(along + 1.5, 0)}L${at(along - 1.5, -3)}`, { stroke: color, width: 1.7 });
}

export const practice: Path = { contours: [Object.freeze<Contour>({ closed: false, knots: [
  [-450, -160, 0, 0, 280, 0], [0, 0, -160, -270, 160, 270], [450, 160, -280, 0, 0, 0],
] })] };
