import { gp, transforms, type Numbers, type Handler, type Vector2, type Vector3 } from "@gemma/core";
import { canvas, moved, steady, travel, type Pen } from "@gemma/ui";
import { clamp, controlDrag, typeOf, vectors } from "@gemma/core/internal.ts";
import { boundsOf } from "./elements.ts";

const width = 245, height = 256;
const plot = { x: 5, y: 5, w: width - 10, h: height - 32 };
const levels = 24, haze = 0.54, { dot, minus, plus, times } = vectors;

type Axis = readonly [axis: 0 | 1 | 2, sign: number];
interface Plane { readonly name: string; readonly right: Axis; readonly up: Axis; readonly through: 0 | 1 | 2 }
export interface Zone { readonly center: Vector3; readonly reach: number; readonly soft: number; readonly normal: Vector3 | null; readonly edge: boolean }
type Places = readonly (Vector3 | null)[];
type Weights = readonly (number | null)[];
interface Radar {
  readonly position: Vector2 | Vector3 | null;
  readonly rotation: number;
  readonly tilt: number;
  readonly angle: boolean;
  readonly field: Zone | null;
  readonly places: Places;
  readonly weights: Weights;
  readonly chosen: number;
  weightAt(at: Numbers): number;
}

export const directionOf = (rotation: number, tilt: number) => transforms.from({ rotation: [0, -tilt, rotation] }).x;

const near = (n: number) => Math.max(-1e5, Math.min(1e5, n)) || 0;

const planes: readonly Plane[] = [
  { name: "XY", right: [0, 1], up: [1, 1], through: 2 },
  { name: "XZ", right: [0, 1], up: [2, -1], through: 1 },
  { name: "ZY", right: [2, 1], up: [1, 1], through: 0 },
];
function fitOf(found: readonly Vector3[], field: Zone | null, still: boolean) {
  const places = found.length < 2 && field ? [field.center, ...found] : found;
  const box = boundsOf(places), span = box.map(([min, max]) => max - min);
  const plane = planes.reduce((best, plane) => span[plane.through] < span[best.through] ? plane : best), { right, up, through } = plane;
  const flat = ([axis, sign]: Axis) => sign * (box[axis][0] + span[axis] / 2);
  const extent = Math.max(span[up[0]], span[right[0]] * plot.h / plot.w) / 2, rim = field ? Math.abs(field.reach) + field.soft : 0;
  const need = extent ? Math.max(extent, still ? Math.min(rim, 8 * extent) : 0) : rim;
  const half = gp.roundUp(clamp(extent ? Math.max(1.3 * extent, need) : Math.max(500, 1.1 * need), 1e-6, 1e12), [1, 1.5, 2, 3, 4, 5, 7.5]), step = half / 4;
  const centered = (axis: Axis) => {
    const middle = Math.round(flat(axis) / step) * step;
    if (!field || field.normal || !still || found.length !== 1) return middle;
    const [i, sign] = axis, center = sign * field.center[i], point = sign * found[0][i];
    const space = half * (i === right[0] ? plot.w / plot.h : 1) * 0.94;
    const low = Math.max(center + rim, point) - space, high = Math.min(center - rim, point) + space;
    return low <= high ? clamp(middle, low, high) : middle;
  };
  return { plane, need, half, middle: [centered(right), centered(up)] as const, depth: box[through][0] + span[through] / 2 };
}
function viewOf({ plane, half, middle: goal, depth }: ReturnType<typeof fitOf>) {
  const { right, up } = plane, scale = plot.h / 2 / travel("half", half), middle = [travel("middle0", goal[0]), travel("middle1", goal[1])] as const;
  return {
    ...plane, half, middle, scale, depth,
    flatten: (at: Vector3): Vector2 => [right[1] * at[right[0]], up[1] * at[up[0]]],
    screen: ([u, v]: Vector2): Vector2 => [width / 2 + near((u - middle[0]) * scale), plot.y + plot.h / 2 - near((v - middle[1]) * scale)],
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

function paintField(p: Pen, field: Zone, view: View, section: Section, weightAt: Radar["weightAt"]) {
  const wash = (share: number) => gp.fade("#ffb45c", share);
  const steps = field.soft > 0 ? levels : 1;
  const bands = Array.from({ length: steps }, (_, i) => ({
    away: field.soft > 0 ? field.soft * (1 - (i + 0.5) / steps) : 0,
    color: wash(1 - (1 - haze * (i + 1) / steps) / (1 - haze * i / steps)),
  }));
  if (field.normal && !section.way) {
    const at: [number, number, number] = [...field.center];
    at[view.through] = view.depth;
    p.rect(plot.x, plot.y, plot.w, plot.h, { fill: wash(haze * weightAt(at)) });
    return;
  }
  if (section.way) {
    const [u, v] = [section.way[0], -section.way[1]], long = 400;
    const offset = dot(section.way, minus(section.center, view.middle));
    const across = (far: number | null): [Vector2, Vector2] => {
      const t = far === null ? -long : Math.max(-long, Math.min(long, (offset + section.at(far)) * view.scale)), x = width / 2 + u * t, y = plot.y + plot.h / 2 + v * t;
      return [[x - v * long, y + u * long], [x + v * long, y - u * long]];
    };
    for (const { away, color } of bands) {
      const [a, b] = across(field.reach + away), [c, d] = across(field.edge ? field.reach - away : null);
      if (away || !field.edge) p.path(gp.trail([a, b, d, c], true), { fill: color });
    }
    if (field.soft) for (const sign of field.edge ? [1, -1] : [1]) p.path(across(field.reach + sign * field.soft), { stroke: "#b8dfdfaa" });
    p.path(across(field.reach), { stroke: "#ffb45c", width: 1.6, glow: 3 });
    return;
  }
  const radius = (far: number) => near(section.at(far) * view.scale), [x, y] = view.screen(section.center);
  for (const { away, color } of bands) {
    const outer = radius(field.reach + away), inner = field.edge ? radius(field.reach - away) : 0;
    if (outer <= inner) continue;
    if (inner > 0) p.circle(x, y, outer, { stroke: color, width: outer - inner });
    else p.circle(x, y, outer, { fill: color });
  }
  if (field.soft) for (const sign of field.edge ? [1, -1] : [1]) {
    const r = radius(field.reach + sign * field.soft);
    if (r > 0) p.circle(x, y, r + 0.5, { stroke: "#b8dfdfaa", width: 1 });
  }
  const front = radius(field.reach);
  if (front > 0) p.circle(x, y, front + 0.8, { stroke: "#ffb45c", width: 1.6 });
}

function paintBlips(p: Pen, view: View, places: Places, weights: Weights, chosen: number) {
  const shades = 16, groups = new Map<number, string>(), crowd = places.length > 400;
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
    if (share > 0.3 && !crowd) p.path(d, { stroke: gp.fade("#8ffbdc", 0.35 * share), width: 3.5 });
    p.path(d, { fill: level < 0 ? "#3a4c4f" : gp.blend("#47605f", "#8ffbdc", share) });
  }
  const spot = places[chosen];
  if (places.length < 2 || !spot) return;
  const [x, y] = view.screen(view.flatten(spot));
  if (crowd) p.circle(x, y, 3, { fill: gp.blend("#47605f", "#8ffbdc", weights[chosen] ?? 0) });
  p.circle(x, y, r + 4, { stroke: "#0c1517", width: 3.4 });
  p.circle(x, y, r + 4, { stroke: "#fffef5", width: 1.4 });
}

function paintWeights(p: Pen, view: View, places: Places, weights: Weights) {
  if (places.length > 8) return;
  const taken: Vector2[] = [];
  places.forEach((at, i) => {
    const weight = weights[i];
    if (!at || weight === null) return;
    const [x, y] = view.screen(view.flatten(at));
    if (x < 14 || x > plot.w - 14 || y < 10 || y > plot.h - 4 || taken.some(([a, b]) => Math.abs(a - x) < 27 && Math.abs(b - y) < 24)) return;
    taken.push([x, y]);
    p.show(String(Math.round(weight * 100) / 100), x, y + (y < 26 ? 15 : -15), undefined, undefined, { size: 11, color: "#fffef5" });
  });
}

export function radar(data: Radar) {
  const { field, places, weights, chosen, weightAt } = data, found = places.filter(place => place !== null);
  const fit = fitOf(found, field, !typeOf("reach") && !typeOf("fadeWidth"));
  const view = viewOf(steady(fit, old => old.plane === fit.plane && old.half >= fit.need)), section = field && sectionOf(field, view);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    const y = height - 14, step = view.half / 2;
    const quiet = { color: "quiet", size: 12 };
    p.show(view.name, 20, y, undefined, undefined, quiet);
    p.path(`M38 ${y - 4}v8m0 -4h14m0 -4v8`, { stroke: "quiet" });
    p.show(step, 56, y, 49, undefined, { ...quiet, align: "start" });
    p.show("1", 112, y, undefined, undefined, quiet);
    p.rect(120, y - 4, 43, 8, { fill: ["#ffb45c89", "#ffb45c00", 90] });
    p.show("0", 170, y, undefined, undefined, quiet);
    p.show(weights[chosen] ?? null, 182, y, width - 192, undefined, { size: 14, align: "end" });
    p.rect(plot.x, plot.y, plot.w, plot.h, {}, () => {
      let lines = "";
      for (let i = -4; i <= 4; i++) {
        const line = (n: number) => (Math.round(n / step) + i) * step;
        const [x, y] = view.screen([line(view.middle[0]), line(view.middle[1])]);
        lines += `M${x} 0V${height}M0 ${y}H${width}`;
      }
      p.path(lines, { stroke: "#2e494c", width: 0.8 });
      if (field && section) paintField(p, field, view, section, weightAt);
      paintBlips(p, view, places, weights, chosen);
      paintWeights(p, view, places, weights);
    });
    if (field && section) handles(p, field, view, section, data);
  }).ports({ output: "weight", at: (height - 14) / height });
}

function handles(p: Pen, field: Zone, view: View, section: Section, { angle, rotation, tilt, position }: Radar) {
  const hub = view.screen(section.center), way = section.way ?? (field.normal ? null : [1, 0]), unit = 1 / view.scale;
  const distance = section.at(field.reach), shown = Math.abs(distance) * view.scale < 18 ? 18 / view.scale : Math.abs(distance);
  const side = distance < 0 && shown === -distance ? -1 : 1;
  const lever = way && times(way, side * shown);
  const inside = ([x, y]: Vector2): Vector2 => [clamp(x, 13, width - 13), clamp(y, 13, plot.y + plot.h - 8)];
  const end = lever && view.screen(plus(section.center, lever)), tip = end && inside(end), seat = inside(hub);
  const outer = section.at(field.reach + field.soft), aside = field.normal ? 27 : 0;
  const direction: Vector2 | null = field.normal ? way : [Math.SQRT1_2, Math.SQRT1_2];
  const edge = direction && view.screen(plus(section.center, direction, outer));
  const rim: Vector2 | null = edge && [edge[0] - direction[1] * aside, edge[1] - direction[0] * aside], held = rim && inside(rim);
  const covered = held && [seat, tip].some(spot => spot && Math.hypot(held[0] - spot[0], held[1] - spot[1]) < 17);
  const square: Vector2 | null = covered ? [held[0], held[1] + (held[1] < plot.h / 2 ? 22 : -22)] : held;
  const { right, up, through } = view, { slope, below, rise } = section;
  const grip = (at: Vector2, onDrag: Handler) => {
    p.circle(...at, 6.5, { fill: "handle", color: "#ffb45c", onDrag, cursor: "grab" });
    p.circle(...at, 11, { onDrag, cursor: "grab" });
  };
  if (square && direction) {
    const onDrag: Handler = controlDrag("fadeWidth", ({ dx, dy }) => {
      const shift = dot([dx, -dy], direction);
      if (field.normal) return { fadeWidth: moved(field.soft, shift, slope * unit, { min: 0 }) };
      if (!shift) return { fadeWidth: field.soft };
      return { fadeWidth: Math.max(0, Math.hypot(Math.max(0, outer + shift * unit), below) - field.reach) };
    });
    p.rect(square[0] - 6, square[1] - 6, 12, 12, { radius: 2, fill: "handle", color: "#d6ffff", onDrag, cursor: "grab" });
    p.circle(...square, 11, { onDrag, cursor: "grab" });
  }
  if (tip) p.path([seat, tip], { stroke: !typeOf("reach") || angle ? "#ffb45caa" : "#80efd6aa", width: 1.2 });
  const [x, y] = seat;
  p.path(`M${x - 10} ${y}h20M${x} ${y - 10}v20`, { stroke: typeOf("position") ? "#80efd6" : "#ffb45c", width: 1.4 });
  grip(seat, controlDrag("position", ({ dx, dy }) => {
    if (!dx && !dy) return { position };
    const next = [...field.center];
    for (const [[axis, sign], way] of [[right, dx], [up, -dy]] as const) next[axis] = moved(next[axis], sign * way, unit);
    return { position: next };
  }));
  if (!tip || !lever) return;
  const initial = Math.hypot(...lever), turn = (dx: number, dy: number) => {
    const pulled = plus(lever, [dx * unit, -dy * unit]), length = Math.hypot(...pulled);
    if (!dx && !dy) return { rotation, tilt };
    if (!length) return {};
    const normal = [0, 0, 0], degrees = (radians: number, from: number) => {
      const target = radians * 180 / Math.PI;
      return moved(from, target - from + 360 * Math.round((from - target) / 360), 1, { stops: 45 });
    };
    for (const [[axis, sign], n] of [[right, pulled[0]], [up, pulled[1]]] as const) normal[axis] = sign * side * n / length * slope;
    normal[through] = rise;
    return {
      tilt: degrees(Math.asin(clamp(normal[2], -1, 1)), tilt),
      rotation: Math.hypot(normal[0], normal[1]) > 1e-9 ? degrees(Math.atan2(normal[1], normal[0]), rotation) : rotation,
    };
  };
  grip(tip, controlDrag(angle ? ["reach", "rotation", "tilt"] : "reach", ({ dx, dy }) => {
    const by = [dx * unit, -dy * unit], difference = Math.hypot(...plus(lever, by)) - initial;
    const reach = !dx && !dy ? field.reach : !field.normal ? Math.hypot(Math.max(0, distance + difference), below)
      : moved(field.reach, side * (angle ? difference : dot(by, lever) / initial) / unit, slope * unit);
    return { reach, ...angle && turn(dx, dy) };
  }));
}
