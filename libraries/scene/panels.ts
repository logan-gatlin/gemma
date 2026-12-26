import { gp, instruments, ui, type Port, type Size, type Tools, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { plural, vectors } from "@gemma/core/internal.ts";
import { crop } from "./clipping.ts";
import { geometryOf, recipeOf, type Geometry } from "./copies.ts";
import { withoutGaps, type Listed } from "./places.ts";
import { program } from "./pushes.ts";
import { projectLine, trim, unproject, type Camera } from "./view.ts";
import type { Force, Wired } from "./shapes.ts";

export type Edge = (point: Vector2) => number;
export type Mounted = ReturnType<typeof mount>;
interface Room extends Size { readonly x?: number; readonly y?: number; readonly margin?: number }
export interface Sights extends Mounted { readonly inner: Vector4; sight(a: Vector3, b: Vector3): readonly [Vector2, Vector2] | null }
export const finderSize = { width: 284, height: 158 };
const { axisGlow, ivory } = instruments, { plus, times } = vectors;
const ground = "#2b4a47", lines = "#4d7470";

const areDots = (shape: object): shape is Listed => "points" in shape && !("links" in shape);
export const countsOf = (rows: Wired) => rows.map(things => {
  if (!things) return null;
  const shapes: readonly Geometry[] = areDots(things) ? [things] : things.filter(thing => thing !== null).map(geometryOf);
  const many = shapes.reduce((sum, shape) => sum + (areDots(shape) ? withoutGaps(shape).length : recipeOf(shape)?.count ?? 1), 0);
  return plural(many, shapes.length && shapes.every(areDots) ? "dot" : "object");
});
export const thingRows = (rows: readonly Port[], counts: readonly (string | null)[] | null | undefined) => ui.column([
  ...rows.map(({ name, value }, i) => ui.ports(ui.readout(value && counts?.[i]), { input: name })), instruments.addInput("object"),
]);

const titled = (forces: readonly (Force | null)[] | null) => forces?.filter(force => force !== null).map(({ push }) => program(push).title ?? "Force").join(" · ") || null;
export const forceRows = (rows: readonly Port<readonly (Force | null)[]>[], alone: string | null = null) => ui.column([
  ...rows.map(({ name, value }) => ui.ports(ui.readout(titled(value)), { input: name })),
  rows.length || !alone ? instruments.addInput("force") : ui.ports(ui.readout(alone), { input: "force" }),
]);

export const box = (x: number, y: number, width: number, height: number): readonly Edge[] =>
  [([px]) => px - x, ([, py]) => py - y, ([px]) => x + width - px, ([, py]) => y + height - py];

export function mount(camera: Pick<Camera, "frame">, { x = 0, y = 0, width, height, margin = 12 }: Room) {
  const { scale, box: [left, top, w, h] } = gp.fit(camera.frame, { x, y, width, height }, margin);
  return {
    left, top, w, h, scale,
    at: ([px, py]: Vector2): Vector2 => [left + px * scale, top + py * scale],
    from: ([gx, gy]: Vector2): Vector2 => [(gx - left) / scale, (gy - top) / scale],
  };
}

export function finder(p: Tools, camera: Camera | null | undefined, { x = 0, y = 0, width, height, margin = 12, under }: Room & { under?(view: Mounted): void }, scene?: (tools: Sights) => void) {
  const { draw, path, line, text } = p;
  p.well(x, y, width, height);
  const inner: Vector4 = [x + 3, y + 3, width - 6, height - 6], edge = box(...inner);
  if (!camera) return p.note("—", { x: x + width / 2, y: y + height / 2 });
  const view = mount(camera, { x, y, width, height, margin });
  const sight = (a: Vector3, b: Vector3) => {
    const seen = projectLine(camera, a, b);
    return seen && trim(view.at(seen[0]), view.at(seen[1]), edge);
  };

  const side = -Math.sign(camera.eye[1]), [left, top, w, h] = inner;
  const rise = (at: Vector2) => unproject(camera, at, 1)[1] - unproject(camera, at, 0)[1];
  const corners: readonly Vector2[] = [[left, top], [left + w, top], [left + w, top + h], [left, top + h]];
  const floor = side ? crop(corners, [at => side * rise(view.from(at)) - 1e-9]) : [];
  if (floor.length > 2) draw.path(gp.trail(floor, true), { fill: ground });
  under?.(view);

  const step = gp.roundUp(camera.height / 8), aim = plus(camera.eye, camera.forward, camera.distance);
  const [ox, oz] = [aim[0], aim[2]].map(n => Math.round(n / step) * step);
  let grid = "";
  for (let i = -12; i <= 12; i++) for (const [a, b] of [
    [[ox + i * step, 0, oz - 12 * step], [ox + i * step, 0, oz + 12 * step]],
    [[ox - 12 * step, 0, oz + i * step], [ox + 12 * step, 0, oz + i * step]],
  ] as const) {
    const seen = sight(a, b);
    if (seen) grid += gp.trail(seen);
  }
  if (grid) path(grid, lines, 0.8);

  const reach = gp.roundUp(camera.height / 5);
  ["X", "Y", "Z"].forEach((name, i) => {
    const tip: [number, number, number] = [0, 0, 0];
    tip[i] = reach;
    const seen = sight([0, 0, 0], tip);
    if (!seen) return;
    line(...seen[0], ...seen[1], axisGlow[i], 1.8);
    const beyond = sight(tip, times(tip, 1.3));
    if (beyond) text(name, beyond[1][0], beyond[1][1] + 4, axisGlow[i], 11);
  });
  const tools: Sights = { ...view, sight, inner };
  scene?.(tools);

  const shade = (...at: Vector4) => at[2] > 0 && at[3] > 0 && draw.rect(...at, { fill: "#0a1113a8" });
  shade(left, top, w, view.top - top);
  shade(left, view.top + view.h, w, top + h - view.top - view.h);
  shade(left, view.top, view.left - left, view.h);
  shade(view.left + view.w, view.top, left + w - view.left - view.w, view.h);
  const [l, t, r, b] = [view.left, view.top, view.left + view.w, view.top + view.h];
  path(`M${l} ${t}H${r}V${b}H${l}Z`, ivory + "50", 0.8);
  const c = Math.min(9, view.w / 3, view.h / 3);
  path(`M${l} ${t + c}V${t}H${l + c}M${r - c} ${t}H${r}V${t + c}M${r} ${b - c}V${b}H${r - c}M${l + c} ${b}H${l}V${b - c}`, ivory, 1.6);
  return tools;
}
