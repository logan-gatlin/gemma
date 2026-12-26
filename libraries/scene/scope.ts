import { gp, instruments, transforms, ui, type Numbers, type Tools, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { arrow } from "@gemma/graphics/board.ts";
import { project } from "./stage.ts";
import { coordinates, windowHeight } from "./table.ts";

export type Point = Vector2 | Vector3;
export type Mechanism = (p: Tools, px: (v: Point) => Vector2, tips: (t: Transform) => readonly Point[]) => void;
interface Showing {
  readonly width?: number; readonly frames: readonly Transform[]; readonly mechanism?: Mechanism; readonly before?: readonly Point[]; readonly after?: readonly Point[]; readonly faint?: number;
  readonly kind?: string; readonly editable?: boolean; readonly solid: boolean; readonly result?: Numbers | null; readonly count?: number; readonly fault?: string | null; readonly note?: string | null;
}
const height = 150, square = 16;

export function scope({ width = 254, frames, mechanism, before = [], after = [], faint = 0, kind, editable, solid, result, count, fault, note }: Showing) {
  const view = (v: Point): Vector2 => solid ? project(v.length === 2 ? [...v, 0] : v) : [v[0], -v[1]];
  const tips = (t: Transform): readonly Point[] => {
    const { x, y, z, origin } = solid ? transforms.solid(t) : t;
    return [x, y, ...solid && z ? [z] : []].map(axis => vectors.plus(origin, axis, 100));
  };
  const left = 8, foot = 24, half = [(width - 8 - left) / 2, (height - 8 - foot) / 2];
  const middle: Vector2 = [left + half[0], 8 + half[1]];
  const all = [...frames.flatMap(frame => [frame.origin, ...tips(frame)]), ...before, ...after].map(view);
  const need = all.reduce((n, [x, y]) => Math.max(n, Math.abs(x) * square / half[0], Math.abs(y) * square / half[1]), 0);
  const least = !editable ? 0.1 : kind === "Point" ? 50 : 0.5;
  const size = instruments.ruling(need || editable ? least : 100, need).square;
  const unit = instruments.travel("size", size), px = (v: Point) => vectors.plus(middle, view(v), square / unit);
  const window = height + 6, tall = count ? window + windowHeight : height;

  const screen = instruments.face(width, tall, p => {
    const { draw, path, line, text } = p;
    p.well(0, 0, width, height);
    if (solid) {
      let floor = "";
      for (let i = -4; i <= 4; i++) {
        const k = i * unit, end = 4 * unit;
        floor += gp.trail([px([k, 0, -end]), px([k, 0, end])]) + gp.trail([px([-end, 0, k]), px([end, 0, k])]);
      }
      path(floor, "#2c4746", 0.8);
      line(...px([0, 0, 0]), ...px([0, 3.6 * unit, 0]), "#4f7270", 1);
    } else {
      let grid = "";
      for (let x = middle[0] % square; x < width - 5; x += square) if (x > 5) grid += `M${x} 5V${height - 5}`;
      for (let y = middle[1] % square; y < height - 5; y += square) if (y > 5) grid += `M5 ${y}H${width - 5}`;
      path(grid, "#263f40", 0.8);
      path(`M${middle[0]} 5V${height - 5}M5 ${middle[1]}H${width - 5}`, "#4f7270", 1);
    }
    if (mechanism) mechanism(p, px, tips);
    else {
      const zero = px([0, 0, 0]);
      const vector = (v: Point, color: string, weight: number) => {
        const end = px(v), dx = end[0] - zero[0], dy = end[1] - zero[1], length = Math.hypot(dx, dy);
        if (kind === "Normal" && length > 0) {
          const a = -dy / length, b = dx / length, [x, y] = zero;
          line(x - 22 * a, y - 22 * b, x + 22 * a, y + 22 * b, color, weight + 1);
          path(`M${x + 6 * a} ${y + 6 * b}l${6 * b} ${-6 * a}l${-6 * a} ${-6 * b}`, color, 1);
        }
        arrow(p, zero, end, color, weight);
      };
      const shade = (color: string, i: number) => i < faint ? color + "80" : color;
      before.forEach((v, i) => {
        if (kind === "Point" && after[i]) line(...px(v), ...px(after[i]), shade("#88b9ae", i), i < faint ? 1 : 1.3);
        if (kind !== "Point") vector(v, shade(instruments.amber, i), i < faint ? 1 : 1.5);
        if (i >= faint && editable) p.bead(...px(v), 6, false, instruments.amber);
        else draw.circle(...px(v), i < faint ? 3 : 5, { stroke: shade(instruments.amber, i), strokeWidth: i < faint ? 1.2 : 1.6, fill: instruments.glass });
      });
      after.forEach((v, i) => {
        if (kind !== "Point") vector(v, shade(instruments.mint, i), i < faint ? 1.4 : 2.3);
        if (kind === "Point" || Math.hypot(...v) === 0) draw.circle(...px(v), i < faint ? 2.4 : 3.4, { fill: shade(instruments.mint, i) });
      });
    }
    if (all.length) text(instruments.markText(size) + " per square", 12, height - 11, instruments.low, 11, "start");
    if (count) coordinates(p, window, result, count, { fault, note });
  });
  const board = gp.div().relative().sizeFull().child(screen.absolute().inset(0));
  if (before.length > faint) board.child(instruments.grip(px(before[before.length - 1]), editable && "move", { unit: size / square, solid }));
  return { board, face: ui.fixed(width, tall, board), tall, window: (window + windowHeight / 2) / tall, at: (y: number) => y / tall };
}
