import { gp, instruments, transforms, ui, type Box, type Face, type Hand, type Numbers, type Off, type Tools, type Vector2, type Vector3 } from "@gemma/core";
import { clamp, vectors } from "@gemma/core/internal.ts";
import { boundsOf, positionOf } from "./elements.ts";

const width = 234, height = 216;
const plot = { x: 5, y: 5, w: width - 10, h: height - 32 };
const levels = 24, haze = 0.54, { dot, minus, plus, times } = vectors;

type Axis = readonly [axis: 0 | 1 | 2, sign: number];
interface Plane { readonly name: string; readonly right: Axis; readonly up: Axis; readonly through: 0 | 1 | 2 }
export interface Zone { readonly center: Vector3; readonly reach: number; readonly soft: number; readonly normal: Vector3 | null; readonly edge: boolean }
type Places = readonly (Vector3 | null)[];
type Weights = readonly (number | null)[];
interface Free { readonly soft: boolean; readonly center: boolean; readonly reach: boolean; readonly angle: boolean }
interface Radar extends Pick<Face, "keep"> {
  readonly field: Zone | null;
  readonly places: Places;
  readonly weights: Weights;
  readonly chosen: number;
  readonly free: Free;
  weightAt(at: Numbers): number;
}

export const directionOf = (rotation: number, tilt: number) => transforms.from({ rotation: [0, -tilt, rotation] }).x;

const near = (n: number) => Math.max(-1e5, Math.min(1e5, n)) || 0;

const planes: readonly Plane[] = [
  { name: "XY", right: [0, 1], up: [1, 1], through: 2 },
  { name: "XZ", right: [0, 1], up: [2, -1], through: 1 },
  { name: "ZY", right: [2, 1], up: [1, 1], through: 0 },
];
function fitOf(places: readonly Vector3[], field: Zone | null, still: boolean) {
  const box = boundsOf(places), span = box.map(([min, max]) => max - min);
  const plane = planes.reduce((best, plane) => span[plane.through] < span[best.through] ? plane : best), { right, up, through } = plane;
  const flat = ([axis, sign]: Axis) => sign * (box[axis][0] + span[axis] / 2);
  const extent = Math.max(span[up[0]], span[right[0]] * plot.h / plot.w) / 2, rim = field ? Math.abs(field.reach) + field.soft : 0;
  const need = extent ? Math.max(extent, still ? Math.min(rim, 8 * extent) : 0) : rim;
  const half = gp.roundUp(clamp(extent ? Math.max(1.3 * extent, need) : Math.max(500, 1.1 * need), 1e-6, 1e12), [1, 1.5, 2, 3, 4, 5, 7.5]), step = half / 4;
  const centered = (axis: Axis) => Math.round(flat(axis) / step) * step;
  return { plane, need, half, middle: [centered(right), centered(up)] as const, depth: box[through][0] + span[through] / 2 };
}
function viewOf({ plane, half, middle: goal, depth }: ReturnType<typeof fitOf>) {
  const { travel } = instruments, { right, up } = plane, scale = plot.h / 2 / travel("half", half), middle = [travel("middle0", goal[0]), travel("middle1", goal[1])] as const;
  return {
    ...plane, half, middle, scale, depth,
    flatten: (at: Vector3): Vector2 => [right[1] * at[right[0]], up[1] * at[up[0]]],
    screen: ([u, v]: Vector2): Vector2 => [plot.w / 2 + near((u - middle[0]) * scale), plot.h / 2 - near((v - middle[1]) * scale)],
  };
}

type View = ReturnType<typeof viewOf>;
interface Section { readonly center: Vector2; readonly below: number; readonly slope: number; readonly rise: number; readonly way: Vector2 | null; at(far: number): number }

function sectionOf(field: Zone, view: View): Section {
  const center = view.flatten(field.center), below = view.depth - field.center[view.through];
  if (!field.normal) {
    return { center, below, slope: 1, rise: 0, way: null, at: far => far > Math.abs(below) ? Math.sqrt(far * far - below * below) : 0 };
  }
  const flat = view.flatten(field.normal), slope = Math.hypot(...flat), rise = field.normal[view.through];
  return { center, below, slope, rise, way: slope > 1e-9 ? [flat[0] / slope, flat[1] / slope] : null,
    at: far => (far - rise * below) / slope };
}

function paintField({ draw, trace, path }: Tools, field: Zone, view: View, section: Section, weightAt: Radar["weightAt"]) {
  const { amber } = instruments;
  const wash = (share: number) => gp.fade(amber, share);
  const steps = field.soft > 0 ? levels : 1;
  const bands = Array.from({ length: steps }, (_, i) => ({
    away: field.soft > 0 ? field.soft * (1 - (i + 0.5) / steps) : 0,
    color: wash(1 - (1 - haze * (i + 1) / steps) / (1 - haze * i / steps)),
  }));
  if (field.normal && !section.way) {
    const at: [number, number, number] = [...field.center];
    at[view.through] = view.depth;
    draw.rect(0, 0, plot.w, plot.h, { fill: wash(haze * weightAt(at)) });
    return;
  }
  if (section.way) {
    const [u, v] = [section.way[0], -section.way[1]], long = 400;
    const offset = dot(section.way, minus(section.center, view.middle));
    const across = (far: number | null): [Vector2, Vector2] => {
      const t = far === null ? -long : Math.max(-long, Math.min(long, (offset + section.at(far)) * view.scale)), x = plot.w / 2 + u * t, y = plot.h / 2 + v * t;
      return [[x - v * long, y + u * long], [x + v * long, y - u * long]];
    };
    for (const { away, color } of bands) {
      const [a, b] = across(field.reach + away), [c, d] = across(field.edge ? field.reach - away : null);
      if (away || !field.edge) draw.path(gp.trail([a, b, d, c], true), { fill: color });
    }
    if (field.soft) {
      path(gp.trail(across(field.reach + field.soft)), "#b8dfdfaa", 1);
      if (field.edge) path(gp.trail(across(field.reach - field.soft)), "#b8dfdfaa", 1);
    }
    trace(gp.trail(across(field.reach)), amber, 1.6);
    return;
  }
  const radius = (far: number) => near(section.at(far) * view.scale), [x, y] = view.screen(section.center);
  for (const { away, color } of bands) {
    const outer = radius(field.reach + away), inner = field.edge ? radius(field.reach - away) : 0;
    if (outer <= inner) continue;
    if (inner > 0) draw.circle(x, y, outer, { stroke: color, strokeWidth: outer - inner });
    else draw.circle(x, y, outer, { fill: color });
  }
  if (field.soft) for (const sign of field.edge ? [1, -1] : [1]) {
    const r = radius(field.reach + sign * field.soft);
    if (r > 0) draw.circle(x, y, r + 0.5, { stroke: "#b8dfdfaa", strokeWidth: 1 });
  }
  const front = radius(field.reach);
  if (front > 0) for (const [color, w] of [[amber + "25", 4.6], [amber, 1.6]] as const)
    draw.circle(x, y, front + w / 2, { stroke: color, strokeWidth: w });
}

function paintBlips({ draw }: Tools, view: View, places: Places, weights: Weights, chosen: number) {
  const { mint } = instruments, shades = 16, groups = new Map<number, string>(), crowd = places.length > 400;
  const add = (share: number | null, d: string) => {
    const level = share === null ? -1 : Math.round(share * shades);
    groups.set(level, (groups.get(level) ?? "") + d);
  };
  const r = crowd ? 1.7 : Math.max(2, Math.min(5, 34 / Math.sqrt(places.length)));
  if (crowd) {
    const cells = new Map<string, { readonly x: number; readonly y: number; share: number | null }>(), pitch = 4;
    places.forEach((at, i) => {
      if (!at) return;
      const [x, y] = view.screen(view.flatten(at)).map(n => Math.floor(n / pitch)), key = x + " " + y;
      const cell = cells.get(key);
      if (!cell) cells.set(key, { x, y, share: weights[i] });
      else cell.share = Math.max(cell.share ?? 0, weights[i] ?? 0);
    });
    for (const { x, y, share } of cells.values()) add(share, `M${x * pitch} ${y * pitch}h3v3h-3Z`);
  } else places.forEach((at, i) => {
    if (!at) return;
    add(weights[i], gp.oval(view.screen(view.flatten(at)), r));
  });
  for (const [level, d] of [...groups].sort(([a], [b]) => a - b)) {
    const share = Math.max(0, level) / shades;
    if (share > 0.3 && !crowd) draw.path(d, { stroke: gp.fade(mint, 0.35 * share), strokeWidth: 3.5 });
    draw.path(d, { fill: level < 0 ? "#3a4c4f" : gp.blend("#47605f", "#8ffbdc", share) });
  }
  const spot = places[chosen];
  if (places.length < 2 || !spot) return;
  const [x, y] = view.screen(view.flatten(spot));
  if (crowd) draw.circle(x, y, 3, { fill: gp.blend("#47605f", "#8ffbdc", weights[chosen] ?? 0) });
  draw.circle(x, y, r + 4, { stroke: "#0c1517", strokeWidth: 3.4 });
  draw.circle(x, y, r + 4, { stroke: instruments.ivory, strokeWidth: 1.4 });
}

function paintWeights({ text }: Tools, view: View, places: Places, weights: Weights) {
  if (places.length > 8) return;
  const taken: Vector2[] = [];
  places.forEach((at, i) => {
    const weight = weights[i];
    if (!at || weight === null) return;
    const [x, y] = view.screen(view.flatten(at));
    if (x < 14 || x > plot.w - 14 || y < 10 || y > plot.h - 4 || taken.some(([a, b]) => Math.abs(a - x) < 27 && Math.abs(b - y) < 24)) return;
    taken.push([x, y]);
    text(String(Math.round(weight * 100) / 100), x, y + (y < 26 ? 19 : -11), instruments.ivory, 11);
  });
}

export function radar({ field, places, weights, chosen, weightAt, free, keep }: Radar) {
  const { face, low, grid, numberText } = instruments, found = places.filter(place => place !== null);
  const fit = fitOf(found.length < 2 && field ? [field.center, ...found] : found, field, free.reach && free.soft);
  const view = viewOf(keep(fit, old => old.plane === fit.plane && old.half >= fit.need)), section = field && sectionOf(field, view);

  const glass = face(width, height, p => {
    p.well(0, 0, width, height);
    p.text(view.name, 10, height - 9, low, 11.5, "start", 30);
    const from = 75, long = 60, bars = 20;
    for (let i = 0; i < bars; i++) {
      p.draw.rect(from + i * long / bars, height - 18, long / bars, 9, { fill: gp.fade(instruments.amber, haze * (1 - i / (bars - 1))) });
    }
    p.text("1", from - 6, height - 9, low, 11.5, "end");
    p.text("0", from + long + 6, height - 9, low, 11.5, "start");
    p.text("Grid " + numberText(view.half / 2, { digits: 6 }), width - 10, height - 9, low, 11.5, "end", 60, false);
  });

  const picture = face(plot.w, plot.h, p => {
    const step = view.half / 2;
    let lines = "";
    for (let i = -4; i <= 4; i++) {
      const line = (n: number) => (Math.round(n / step) + i) * step;
      const [x, y] = view.screen([line(view.middle[0]), line(view.middle[1])]).map(n => Math.round(n * 10) / 10);
      if (x >= 0 && x <= plot.w) lines += `M${x} 0V${plot.h}`;
      if (y >= 0 && y <= plot.h) lines += `M0 ${y}H${plot.w}`;
    }
    p.path(lines, grid, 0.8);
    if (field && section) paintField(p, field, view, section, weightAt);
    paintBlips(p, view, places, weights, chosen);
    paintWeights(p, view, places, weights);
  });

  const root = gp.div().sizeFull().relative().child(glass)
    .child(gp.div().absolute().left(plot.x).top(plot.y).size(plot.w, plot.h).overflowHidden().child(picture));
  if (field && section) mountHandles(root, field, view, section, free);
  return ui.fixed(width, height, root);
}
radar.weight = 0.5;
radar.height = height;

function mountHandles(root: Box, field: Zone, view: View, section: Section, free: Free) {
  const { amber, face, glass, grip, mint } = instruments, front = free.reach || free.angle;
  const hub = view.screen(section.center), way = section.way ?? (field.normal ? null : [1, 0]), unit = 1 / view.scale;
  const mount = ([x, y]: Vector2, action: string | Off, data: unknown) => root.child(grip([plot.x + x, plot.y + y], action, data));
  const distance = section.at(field.reach), shown = Math.abs(distance) * view.scale < 18 ? 18 / view.scale : Math.abs(distance);
  const side = distance < 0 && shown === -distance ? -1 : 1;
  const lever = way && times(way, side * shown);
  const inside = ([x, y]: Vector2): Vector2 => [Math.max(8, Math.min(plot.w - 8, x)), Math.max(8, Math.min(plot.h - 8, y))];
  const end = lever && view.screen(plus(section.center, lever)), tip = end && inside(end), seat = inside(hub);
  const outer = section.at(field.reach + field.soft), aside = field.normal ? 27 : 0;
  const direction: Vector2 | null = field.normal ? way : [Math.SQRT1_2, Math.SQRT1_2];
  const edge = direction && view.screen(plus(section.center, direction, outer));
  const rim: Vector2 | null = edge && [edge[0] - direction[1] * aside, edge[1] - direction[0] * aside], held = rim && inside(rim);
  const covered = held && [seat, tip].some(spot => spot && Math.hypot(held[0] - spot[0], held[1] - spot[1]) < 17);
  const square: Vector2 | null = covered ? [held[0], held[1] + (held[1] < plot.h / 2 ? 22 : -22)] : held;
  const lit = (color: string, at: Vector2, shown: Vector2) => at.every((n, i) => Math.abs(n - shown[i]) < 1) ? color : gp.blend(color, glass, 0.5);
  root.child(gp.div().absolute().left(plot.x).top(plot.y).size(plot.w, plot.h).overflowHidden().child(face(plot.w, plot.h, p => {
    if (rim && square) p.handle(square[0] - 5.5, square[1] - 5.5, 11, 11, 2, !free.soft, lit("#d6ffff", rim, square));
    if (tip) p.line(...seat, ...tip, (front ? amber : mint) + "a0", 1.2);
    p.plus(...seat, free.center ? lit(amber, hub, seat) : mint, 9);
    p.bead(...seat, 6, !free.center, lit(amber, hub, seat));
    if (end && tip) p.bead(...tip, 6, !front, lit(amber, end, tip));
  })));
  const { right, up, through } = view;
  if (square) mount(square, free.soft && "soften", {
    unit, direction, outer, reach: field.reach, below: section.below, slope: section.slope, round: !field.normal,
  });
  mount(seat, free.center && "move", { right, up, unit });
  if (tip) mount(tip, front && "front", {
    right, up, through, unit, lever, side, distance, free,
    slope: section.slope, rise: section.rise, below: section.below, round: !field.normal,
  });
}

export interface Center { readonly right: Axis; readonly up: Axis; readonly unit: number }
interface Arc { readonly reach: number; readonly below: number; readonly slope: number; readonly round: boolean }
export interface Soft extends Arc { readonly unit: number; readonly direction: Vector2; readonly outer: number }
export interface Front extends Center, Omit<Arc, "reach"> {
  readonly through: 0 | 1 | 2;
  readonly lever: Vector2;
  readonly side: number;
  readonly distance: number;
  readonly rise: number;
  readonly free: Free;
}
interface Pull<D> extends Hand {
  readonly start: { readonly position: Vector2 | Vector3 | null; readonly reach: number | null; readonly fadeWidth: number | null };
  readonly config: { readonly rotation?: number; readonly tilt?: number };
  readonly data: D;
}

export function pullCenter({ start, dx, dy, moved, data: { right, up, unit } }: Pull<Center>) {
  const position: [number, number, number] = [...positionOf(start.position) ?? [0, 0, 0] as const];
  for (const [[axis, sign], way] of [[right, dx], [up, -dy]] as const) if (way) position[axis] = moved(position[axis], sign * way, unit);
  return { position };
}

export function pullFront({ config: { rotation = 0, tilt = 0 }, start, dx, dy, moved, settled, turned, data }: Pull<Front>) {
  const { right, up, through, unit, lever, side, distance, slope, rise, below, round, free } = data;
  if (!dx && !dy || start.reach === null) return {};
  const by = [dx * unit, -dy * unit], held = Math.hypot(...lever), pulled = plus(lever, by), length = Math.hypot(...pulled);
  if (round) return { reach: moved(start.reach, (length - held) / unit, way => Math.hypot(Math.max(0, distance + way * unit), below)) };
  const next: { reach?: number; tilt?: number; rotation?: number } = {}, travel = side * (free.angle ? length - held : dot(by, lever) / held);
  if (free.reach) next.reach = settled((distance + travel) * slope + rise * below, slope * unit);
  if (free.angle && length > 0) {
    const normal = [0, 0, 0], degrees = (n: number) => n * 180 / Math.PI;
    for (const [[axis, sign], n] of [[right, pulled[0]], [up, pulled[1]]] as const) normal[axis] = sign * side * n / length * slope;
    normal[through] = rise;
    next.tilt = turned(degrees(Math.asin(Math.max(-1, Math.min(1, normal[2])))), tilt);
    next.rotation = Math.hypot(normal[0], normal[1]) > 1e-9 ? turned(degrees(Math.atan2(normal[1], normal[0])), rotation) : rotation;
  }
  return next;
}

export const pullSoft = ({ start, dx, dy, moved, data: { unit, direction, outer, reach, below, slope, round } }: Pull<Soft>) => start.fadeWidth === null ? {} : {
  fadeWidth: moved(start.fadeWidth, dot([dx, -dy], direction), round ? way => Math.hypot(Math.max(0, outer + way * unit), below) - reach : slope * unit, { min: 0 }),
};
