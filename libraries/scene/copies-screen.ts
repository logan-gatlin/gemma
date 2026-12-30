import { gp, type Bounds, type Picture, type Handler, type Sets, type Vector2, type Vector3 } from "@gemma/core";
import { loose, nodeError, typeOf, vectors } from "@gemma/core/internal.ts";
import { glass, handle, picture, plot } from "@gemma/graphics/board.ts";
import { canvas, moved, steady, travel, type Pen } from "@gemma/ui";
import { axisGlow, front, measures, orbit, spin, type Orbit, type Eye } from "./orbit.ts";
import { frameOf, height, width } from "./portrait.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";
import { three } from "@gemma/graphics/matrices.ts";

interface Frame { readonly center: Vector3; readonly scale: number }
export interface Told extends Frame { readonly half: Vector3; readonly view: Vector2; readonly picture?: Picture; readonly dots?: readonly Vector3[] }
type At = (point: Vector3) => Vector2;
const { abs, ceil, floor, max, min, sign } = Math, { dot, minus } = vectors;

const placing = ({ center, scale }: Frame, { right, up }: Eye): At => point => {
  const away = minus(point, center);
  return [width / 2 + scale * dot(away, right), height / 2 - scale * dot(away, up)];
};

function grid({ center, half, scale }: Told, { toward }: Eye, at: At, level: number) {
  const step = gp.roundUp(12 / scale);
  if (2 * min(half[0], half[2]) < step || abs(toward[1]) < 0.01) return;
  const [[x0, x1], [z0, z1]] = [0, 2].map(axis => [center[axis] - half[axis], center[axis] + half[axis]]);
  const between = (from: number, to: number) => [from, ...Array.from({ length: max(0, ceil(to / step) - floor(from / step) - 1) }, (_, i) => (floor(from / step) + 1 + i) * step), to];
  const lines = [...between(x0, x1).map((x): Vector3[] => [[x, level, z0], [x, level, z1]]), ...between(z0, z1).map((z): Vector3[] => [[x0, level, z], [x1, level, z]])];
  return lines.map(line => gp.trail(line.map(at))).join("");
}

function calm({ center, scale, view }: Told): Frame {
  const fresh = { center, scale, view }, kept = steady(fresh, old => old.view.every((n, i) => n === view[i])), ms = kept === fresh ? 300 : 0;
  return {
    scale: scale * travel("zoom", kept.scale / scale, ms),
    center: three(i => center[i] + travel("shift" + i, kept.center[i] - center[i], ms)),
  };
}

function lift(p: Pen, [x, y]: Vector2, level: number, unit: number) {
  const locked = typeOf("floor"), onDrag: Handler | Sets = locked ? { floor: level } : ({ dy }) => ({ floor: moved(level, -dy, unit, { stops: [0] }) });
  const left = x + (x > width / 2 ? -78 : 16);
  for (const side of [-1, 1]) p.path(`M${x - 4} ${y + 8.5 * side}l4 ${3 * side}l4 ${-3 * side}`, { stroke: "#ffb45c", width: 1.6, opacity: loose("floor") });
  p.show(level, left, y - 10, 62, 20, { fill: locked ? "glass" : "paper", color: locked ? "cable" : "y", size: 13, cursor: "ns-resize", onDrag });
  handle(p, [x, y], { onDrag, opacity: loose("floor"), cursor: "ns-resize" });
}

export function preview(node: Orbit, told: Told | null | undefined, veiled = false, { floor, base = 0 }: { floor?: number | null; base?: number } = {}) {
  const board = gp.div().relative().size(width, height).overflowHidden()
    .child(canvas(width, height, p => p.rect(0, 0, width, height, "glass")));
  if (!told || nodeError()) return board.child(canvas(width, height, p => p.show(null, 5, 5, width - 10, height - 10)).absolute().inset(0));
  const { picture, dots, view, center, half } = told, eye = orbit(view), frame = floor === undefined ? told : calm(told), at = placing(frame, eye);
  const level = floor ?? base, near = floor == null || abs(level - center[1]) <= half[1] * (1 + 1e-9);
  const ground = near && grid({ ...told, scale: frame.scale }, eye, at, level);
  const point = (x: number, z: number) => at([center[0] + x * half[0], level, center[2] + z * half[2]]);
  const corner = floor != null && near && eye.up[1] >= 0.2 && point(sign(eye.toward[0]), sign(eye.toward[2]));
  const [x, y] = at(center), share = frame.scale / told.scale;
  board.child(gp.canvas(({ draw }) => {
    if (ground) draw.path(ground, { stroke: "#3a5a58", strokeWidth: 0.8 });
    if (corner) draw.path(gp.trail([point(-1, -1), point(1, -1), point(1, 1), point(-1, 1)], true), { stroke: typeOf("floor") ? "#63edcd" : "#ffb45c", strokeWidth: 1.4 });
    if (picture) draw.image(picture, x - share * width / 2, y - share * height / 2, share * width, share * height);
    if (dots) draw.path(dots.map(at).map(pt => gp.oval(pt, 1.2)).join(""), { fill: "#fffaef" });
  }, { width, height }).absolute().inset(0).opacity(veiled ? 0.48 : 1));
  return board.child(canvas(width, height, p => {
    measures(p, width, height, frame.scale);
    axisGlow.forEach((stroke, i) => p.path([[width - 26, height - 24], [width - 26 + 15 * eye.right[i], height - 24 - 15 * eye.up[i]]], { stroke, width: 2 }));
    p.rect(0, 0, width, height, { cursor: "grab", onDrag: spin(node) });
    if (corner) lift(p, corner, level, 1 / (frame.scale * eye.up[1]));
  }).absolute().inset(0));
}

export function flatScreen(copies: Drawing | null, extent?: Bounds | null, veiled = false) {
  const { center, scale } = frameOf(extent, front);
  return plot({ width, height, sheet: glass, picture: copies && picture([copies], { width, height }, { scale, center: [center[0], center[1]] }).opacity(veiled ? 0.48 : 1) }, p => {
    if (!copies?.layers.length) return void p.show(null, 0, 0, width, height);
    measures(p, width, height, scale, null, "#101c20");
  });
}
