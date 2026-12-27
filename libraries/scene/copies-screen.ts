import { gp, instruments, ui, type Bounds, type Face, type Hand, type Picture, type Tools, type Vector2, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { glass, picture, plot } from "@gemma/graphics/board.ts";
import { canvas } from "@gemma/ui";
import { axisGlow, front, measures, orbit, scaleBar, spin, type Eye } from "./orbit.ts";
import { frameOf, height, width } from "./portrait.ts";
import { tag } from "./table.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";
import { three } from "@gemma/graphics/matrices.ts";

interface Frame { readonly center: Vector3; readonly scale: number }
export interface Told extends Frame { readonly half: Vector3; readonly view: Vector2; readonly picture?: Picture; readonly dots?: readonly Vector3[] }
interface Floor { readonly level: number; readonly locked: boolean }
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

const plate: Vector2 = [54, 18], beside = (x: number) => x + (x > width / 2 ? -46 : 46);
function cornerOf({ center, half }: Told, { toward, up }: Eye, at: At, level: number) {
  if (up[1] < 0.2) return null;
  return at([center[0] + sign(toward[0]) * half[0], level, center[2] + sign(toward[2]) * half[2]]);
}
function edge({ path }: Pick<Tools, "path">, { center, half }: Told, at: At, { level, locked }: Floor) {
  const corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(([x, z]): Vector3 => [center[0] + x * half[0], level, center[2] + z * half[2]]);
  path(gp.trail(corners.map(at), true), locked ? instruments.mint : instruments.amber, 1.4);
}
function knob(p: Tools, [x, y]: Vector2, { level, locked }: Floor) {
  const { amber, axisInk, mint } = instruments;
  if (locked) p.bead(x, y, 6.5, true, mint);
  else {
    for (const side of [-1, 1]) p.path(`M${x - 4} ${y + 10 * side}l4 ${4 * side}l4 ${-4 * side}`, amber, 1.6);
    p.disc(x, y, 6.5, "brass");
  }
  tag(p, [beside(x), y + 5], plate[0], level, { ink: axisInk[1], locked });
}
const gripsAt = ([x, y]: Vector2, unit: number, locked: boolean) => [instruments.grip([x, y], !locked && "lift", { unit }), instruments.grip([beside(x), y + 5], !locked && "lift", { unit }, plate)]
  .map(grip => grip.cursor("ns-resize"));
export const lifted = ({ start, dy, data: { unit }, moved }: Pick<Hand, "dy" | "moved"> & { readonly start: { readonly floor: number | null }; readonly data: { readonly unit: number } }) =>
  ({ floor: moved(start.floor ?? 0, -dy, unit, { stops: [0] }) });

function calm({ center, scale, view }: Told, keep: Face["keep"]): Frame {
  const fresh = { center, scale, view }, kept = keep(fresh, old => old.view.every((n, i) => n === view[i])), ms = kept === fresh ? 300 : 0;
  return {
    scale: scale * instruments.travel("zoom", kept.scale / scale, ms),
    center: three(i => center[i] + instruments.travel("shift" + i, kept.center[i] - center[i], ms)),
  };
}

function solidIn(told: Told, floor: Floor | undefined, keep: Face["keep"] | undefined) {
  const eye = orbit(told.view), frame = keep ? calm(told, keep) : told, at = placing(frame, eye);
  const near = !floor || abs(floor.level - told.center[1]) <= told.half[1] * (1 + 1e-9);
  return { told, eye, frame, at, near, corner: floor && near ? cornerOf(told, eye, at, floor.level) : null };
}
export function solidScreen(told: Told | null | undefined, { veiled, error, floor, keep }: { readonly veiled?: boolean; readonly error?: string | null; readonly floor?: Floor; readonly keep?: Face["keep"] } = {}) {
  const fault = error ?? (told?.picture && instruments.faultOf(told.picture)), solid = told && solidIn(told, floor, keep), corner = fault ? null : solid?.corner;
  const face = instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (fault) return instruments.complain(p, fault);
    if (!solid) return p.note("—");
    const { told, eye, frame, at, near } = solid;
    const base = near && grid({ ...told, scale: frame.scale }, eye, at, floor?.level ?? 0);
    if (base) p.path(base, "#3a5a58", 0.8);
    if (corner && floor) edge(p, told, at, floor);
    const [x, y] = at(told.center), share = frame.scale / told.scale;
    if (told.picture) p.picture(told.picture, x - share * width / 2, y - share * height / 2, share * width, share * height);
    if (told.dots) p.draw.path(told.dots.map(at).map(([x, y]) => `M${x - 1.2} ${y}a1.2 1.2 0 1 1 2.4 0a1.2 1.2 0 1 1-2.4 0Z`).join(""), { fill: instruments.ivory });
    if (veiled) p.veil();
    if (corner && floor) knob(p, corner, floor);
    scaleBar(p, frame.scale, instruments.low);
    [0, 1, 2].forEach(axis => p.line(width - 26, height - 24, width - 26 + 15 * eye.right[axis], height - 24 - 15 * eye.up[axis], instruments.axisGlow[axis], 2));
  }).onDrag(ui.action("look"), { follows: true });
  if (!solid || !corner || !floor) return ui.fixed(width, height, face);
  const grips = gripsAt(corner, 1 / (solid.frame.scale * solid.eye.up[1]), floor.locked);
  return ui.fixed(width, height, gp.div().sizeFull().relative().overflowHidden().child(face.absolute().inset(0)).children(grips));
}

export function preview(told: Told | null | undefined, veiled = false, error?: string | null) {
  const board = gp.div().relative().size(width, height).overflowHidden()
    .child(canvas(width, height, p => p.rect(0, 0, width, height, "glass")));
  if (error || !told) return board.child(canvas(width, height, p => p.show(null, 5, 5, width - 10, height - 10)).absolute().inset(0));
  const { picture, dots, view, scale } = told, eye = orbit(view), at = placing(told, eye), base = grid(told, eye, at, 0);
  board.child(gp.canvas(({ draw }) => {
    if (base) draw.path(base, { stroke: "#3a5a58", strokeWidth: 0.8 });
    if (picture) draw.image(picture, 0, 0, width, height);
    if (dots) draw.path(dots.map(at).map(pt => gp.oval(pt, 1.2)).join(""), { fill: "#fffaef" });
  }, { width, height }).absolute().inset(0).opacity(veiled ? 0.48 : 1));
  return board.child(canvas(width, height, p => {
    measures(p, width, height, scale);
    axisGlow.forEach((stroke, i) => p.path([[width - 26, height - 24], [width - 26 + 15 * eye.right[i], height - 24 - 15 * eye.up[i]]], { stroke, width: 2 }));
    p.rect(0, 0, width, height, { cursor: "grab", onDrag: spin(view) });
  }).absolute().inset(0));
}

export function flatScreen(copies: Drawing | null, extent?: Bounds | null) {
  const { center, scale } = frameOf(extent, front);
  return plot({ width, height, sheet: glass, picture: copies && picture([copies], { width, height }, { scale, center: [center[0], center[1]] }) }, p => {
    if (!copies?.layers.length) return void p.show(null, 0, 0, width, height);
    measures(p, width, height, scale, null, "#101c20");
  });
}
