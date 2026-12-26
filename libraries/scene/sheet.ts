import { gp, instruments, ui, type Hand, type Tools, type Vector2 } from "@gemma/core";
import { clamp, vectors } from "@gemma/core/internal.ts";
import { arrow, steady, type Scaled } from "@gemma/graphics/board.ts";
import { coordinates, free, needed, shrink, snap, tag, windowHeight } from "./table.ts";

interface Values { readonly position: Vector2 | null; readonly rotation: number | null; readonly scale: number | Vector2 | null; readonly pivot: Vector2 | null }
interface Standing extends Values { readonly connected: readonly string[]; readonly result: Vector2 | null }
interface Measure { readonly i: number; readonly axis: Vector2; readonly unit: number }
interface Stretch { readonly way: Vector2; readonly far: number }
export type Pulls = { slide: number; across: number; up: number; turn: undefined; swing: undefined; measure: Measure; stretch: Stretch; pin: number };
interface Drag<D = unknown> extends Pick<Hand, "dx" | "dy" | "moved" | "turned"> { readonly config: { readonly rotation: number }; readonly connected: readonly string[]; readonly start: Values; readonly data: D }
const square = 24, width = 270, height = 254 + instruments.jack, top = 20, left = 38;
const middle: Vector2 = [(left + width) / 2, (top + height) / 2], reach: Vector2 = [4, 3.5], { minus, plus } = vectors;
const wheel = 63, largest = 2.5, origo: Vector2 = [0, 0];

const exit = (at: Vector2, way: Vector2, room: Vector2) => at.some((n, i) => Math.abs(n) >= room[i]) ? 0
  : Math.min(...at.map((n, i) => way[i] ? (Math.sign(way[i]) * room[i] - n) / way[i] : Infinity));
const both = (make: (i: number) => number): Vector2 => [make(0), make(1)];
const heading = (degrees: number): Vector2 => [Math.cos(degrees * Math.PI / 180), -Math.sin(degrees * Math.PI / 180)];

const turning = (offset: number) => ({ config, start, dx, dy, turned }: Drag) => {
  if (!dx && !dy || start.rotation === null) return {};
  const [x, y] = plus([dx, dy], heading(start.rotation + offset), wheel);
  return { rotation: turned(Math.atan2(-y, x) * 180 / Math.PI - offset, config.rotation) };
};

function swept({ start: { position, pivot }, dx, dy, data: size }: Drag<number>) {
  const unit = size / square, by = (n: number, i: number) => {
    const at = (position?.[i] ?? 0) + (pivot?.[i] ?? 0), limit = reach[i] * size;
    return n && (clamp(at + n * unit, -limit, limit) - at) / unit;
  };
  return { unit, way: [by(dx, 0), by(-dy, 1)] as const };
}
const slide = (axes: readonly number[]) => (event: Drag<number>) => {
  const { start: { position }, dx, dy, moved } = event, { unit, way } = swept(event);
  return !dx && !dy || !position ? {} : { position: both(i => axes.includes(i) ? moved(position[i], way[i], unit) : position[i]) };
};

export const actions = {
  slide: slide([0, 1]), across: slide([0]), up: slide([1]), turn: turning(0), swing: turning(180),
  measure({ start, dx, dy, moved, data: { i, axis, unit } }: Drag<Measure>) {
    if (typeof start.scale === "number" || !start.scale) return {};
    const scale: [number, number] = [...start.scale];
    scale[i] = moved(scale[i], dx * axis[0] + dy * axis[1], 1 / unit);
    return { scale };
  },
  stretch({ start: { scale }, dx, dy, moved, data: { way, far } }: Drag<Stretch>) {
    if (!dx && !dy || typeof scale === "number" || !scale) return {};
    const from = Math.abs(scale[0]) >= Math.abs(scale[1]) ? scale[0] : scale[1], to = moved(from, dx * way[0] + dy * way[1], (from || 1) / far);
    return { scale: both(i => !from || scale[i] === from ? to : snap(scale[i] * to / from, 1e-6)) };
  },
  pin(event: Drag<number>) {
    const { start: { position, rotation, scale, pivot }, connected, dx, dy, moved, data: size } = event, { unit, way } = swept(event);
    if (!dx && !dy || !pivot) return {};
    if (!position || rotation === null || typeof scale === "number" || !scale || !["position", "rotation", "scale"].every(key => free(connected, key)) || !scale.every(Boolean))
      return { pivot: both(i => moved(pivot[i], way[i], unit)) };
    const [c, s] = heading(-rotation), local = [way[0] * c + way[1] * s, way[1] * c - way[0] * s];
    const next = both(i => moved(pivot[i], local[i], unit / scale[i])), [x, y] = both(i => (next[i] - pivot[i]) * scale[i]);
    const by = [x * c - y * s, x * s + y * c];
    return { pivot: next, position: both(i => snap(position[i] + by[i] - next[i] + pivot[i], size / 1e6)) };
  },
};

export function sheet(face: Scaled, { connected, result, ...held }: Standing) {
  const present = Object.values(held).every(value => value !== null);
  const { position, rotation, scale, pivot } = { position: held.position ?? origo, rotation: held.rotation ?? 0, scale: held.scale ?? 1, pivot: held.pivot ?? origo };
  const uniform: Vector2 = typeof scale === "number" ? [scale, scale] : scale;
  const { square: size, shown, squares } = steady(face, instruments.ruling(face.config.square, present ? needed({ position, pivot }, reach) : 0));
  const origin = middle.map((n, i) => {
    if (!present) return n;
    const shift = (position[i] + pivot[i]) / shown * square * (i ? -1 : 1);
    return n + clamp(shift, i ? -59 : -45, i ? 59 : 45) - shift;
  });
  const px = ([x, y]: Vector2): Vector2 => [origin[0] + x / shown * square, origin[1] - y / shown * square];
  const { axisInk, axisGlow, mint } = instruments, { linear } = gp;
  const locked = Object.fromEntries(["position", "rotation", "scale", "pivot"].map(key => [key, !free(connected, key)]));
  const hub = px(plus(position, pivot));
  const [ux, uy] = present ? heading(rotation) : [1, 0];
  const k = present ? shrink(uniform, largest) * square : square;
  const card = ([x, y]: Vector2): Vector2 => {
    const a = (x - pivot[0] / shown) * uniform[0] * k, b = (y - pivot[1] / shown) * uniform[1] * k;
    return [hub[0] + a * ux + b * uy, hub[1] + a * uy - b * ux];
  };

  const angleTag: Vector2 = [
    Math.min(width - 20, Math.max(left + 20, hub[0] + ux * (wheel + 9))),
    hub[1] + uy * wheel + (uy > 0 ? 17 : -17),
  ];
  const dimensions = ([[0, -1], [-1, 0]] as const).map((edge, i) => {
    const sign = Math.sign(uniform[1 - i]) || 1;
    const outward: Vector2 = i ? [-ux * sign, -uy * sign] : [-uy * sign, ux * sign], beside = plus(card(edge), outward, 18);
    const side = beside[0] * ux + beside[1] * uy > hub[0] * ux + hub[1] * uy ? 1 : -1, bead = plus(hub, [ux, uy], side * wheel);
    const along: Vector2 = i ? side > 0 && uy > 0 === ux > 0 ? [uy, -ux] : [-uy, ux] : [-side * ux, -side * uy];
    return { center: plus(beside, along, exit(minus(beside, bead), along, [23, 17])), outward };
  });

  function hang(p: Tools) {
    const { draw, path, line } = p, [x, y] = hub;
    draw.circle(x, y, wheel, { stroke: "#ffffff90", strokeWidth: 9 });
    draw.circle(x, y, wheel + 4.5, { stroke: "#6b787c", strokeWidth: 0.8 });
    draw.circle(x, y, wheel - 4.5, { stroke: "#6b787c", strokeWidth: 0.8 });
    let marks = "";
    for (let i = 0; i < 24; i++) {
      const [c, s] = heading(i * 15), from = wheel - 4.5, to = from + (i % 6 ? 3 : 9);
      marks += gp.trail([[x + c * from, y + s * from], [x + c * to, y + s * to]]);
    }
    path(marks, "#4d585c", 1);
    p.rod(x, top, x, y, 3.4, "steel");
    p.rod(left, y, x, y, 3.4, "steel");

    const corners = ([[-1, -1], [1, -1], [1, 1], [-1, 1]] as const).map(card);
    const outline = gp.trail(corners, true);
    draw.path(outline, { fill: "#e79a2a6e", stroke: "#8a5a14", strokeWidth: 1.4, round: true });
    const origin = card([0, 0]);
    ([[1, 0], [0, 1]] as const).forEach((axis, i) => arrow(p, origin, card(axis), axisInk[i]));

    for (const [i, a, b] of [[0, [-1, -1], [1, -1]], [1, [-1, -1], [-1, 1]]] as const) {
      const { center, outward } = dimensions[i];
      const edge = [card(a), card(b)].map(([cx, cy]): Vector2 => [cx + outward[0] * 9, cy + outward[1] * 9]);
      line(...edge[0], ...edge[1], axisInk[i], 1);
      for (const [cx, cy] of edge) line(cx - outward[0] * 4, cy - outward[1] * 4, cx + outward[0] * 4, cy + outward[1] * 4, axisInk[i], 1.2);
      if (Math.hypot(center[0] - x, center[1] - y) > 16) tag(p, center, 30, uniform[i], { ink: axisInk[i], locked: locked.scale, size: 11, digits: 3 });
    }
    p.bead(x - ux * wheel, y - uy * wheel, 6.6, locked.rotation, "#cdcdc5");
    p.bead(x + ux * wheel, y + uy * wheel, 6.6, locked.rotation, axisGlow[0]);
    tag(p, angleTag, 38, rotation, { ink: axisInk[0], locked: locked.rotation, size: 11, unit: "°" });
    const [cx, cy] = card([1, 1]);
    p.handle(cx - 5.5, cy - 5.5, 11, 11, 2, locked.scale, "#cdcdc5");
    if (locked.pivot) p.bead(...hub, 7, true, mint);
    else {
      p.disc(x, y, 7, "brass");
      draw.circle(x, y, 1.8, { fill: "#20272a" });
    }
  }

  const paper = instruments.face(width, height, p => {
    const { draw, path } = p;
    p.opening(0, 0, width, height, { fill: "#f7f3e4" });
    draw.rect(left, top, width - left - 1, height - top - 1, { fill: "#f7f3e4" });
    let fine = "", axes = `M${origin[0]} ${top}V${height - 1}M${left} ${origin[1]}H${width - 1}`;
    for (let i = -10; i <= 10; i++) {
      if (!i) continue;
      const x = origin[0] + i * square, y = origin[1] + i * square;
      if (x > left && x < width - 1) fine += `M${x} ${top}V${height - 1}`;
      if (y > top && y < height - 1) fine += `M${left} ${y}H${width - 1}`;
    }
    path(fine, "#b9d3cf", 0.8);
    path(axes, "#6f9a96", 1.1);
  });

  const frame = instruments.face(width, height + 6 + windowHeight, p => {
    const { draw, path, line, text } = p;
    draw.rect(1, 1, width - 2, top - 1, { radius: 3, fill: linear("#f4f6f5", "#aab4b6"), shadow: p.cast(1.4) });
    draw.rect(1, top, left - 1, height - top - 1, { fill: linear("#eef1f0", "#c2cacb", 90), shadow: { x: 1.2, blur: 1.5, color: "#0b10135c" } });
    let ticks = "";
    for (let i = -10; i <= 10; i++) {
      const x = origin[0] + i * square, y = origin[1] - i * square, even = i % 2 === 0;
      if (x > left + 6 && x < width - 6) {
        ticks += `M${x} ${top}v${even ? -4 : -3}`;
        if (even && Math.abs(x - (present ? hub[0] : 0)) > 18) text(instruments.markText(i * size), x, 13, instruments.ink, 11, "middle", 38);
      }
      if (y > top + 6 && y < height - 6) {
        ticks += `M${left} ${y}h${even ? -4 : -3}`;
        const name = instruments.markText(i * size), room = left - 8;
        if (even && Math.abs(y - (present ? hub[1] : 0)) > 14) text(name, left - 6, y + 4, instruments.ink, Math.min(11, room / instruments.measure(name)), "end");
      }
    }
    path(ticks, instruments.legend, 1);
    p.screw(left / 2, 11, 4);
    coordinates(p, height + 6, result, 2);
    if (!present) return;
    const carriage = (cx: number, cy: number, i: number) => {
      const w = i ? 14 : 20, h = i ? 20 : 14, ink = p.handle(cx - w / 2, cy - h / 2, w, h, 3, locked.position);
      if (i) line(cx - 4, cy, cx + 4, cy, ink, 2);
      else line(cx, cy - 4, cx, cy + 4, ink, 2);
    };
    carriage(hub[0], 11, 0);
    carriage(left - 11, hub[1], 1);
  });

  const tall = height + 6 + windowHeight, at = (top + 13) / tall;
  const inside = () => gp.div().absolute().left(left).top(top).size(width - left - 1, height - top - 1).overflowHidden();
  const board = gp.div().sizeFull().relative().child(paper.absolute().left(0).top(0).size(width, height));
  if (present) board.child(inside().child(instruments.face(width, height, hang).absolute().left(-left).top(-top).size(width, height)));
  board.child(frame.absolute().inset(0));
  if (present) {
    const [x, y] = hub, grips = inside().child(gp.div().absolute().inset(0).onDrag(!locked.position && ui.action("slide", size)));
    const handle = (key: string, [x, y]: Vector2, action: string, data?: unknown, size?: number | Vector2) => {
      const part = instruments.grip([x - left, y - top], !locked[key] && action, data, size);
      grips.child(part);
      return part;
    };
    dimensions.forEach(({ center }, i) => {
      if (Math.hypot(center[0] - x, center[1] - y) > 16) handle("scale", center, "measure", { i, axis: (i ? [uy, -ux] : [ux, uy]).map(n => pivot[i] > 0 ? -n : n), unit: k }, [30, 18]);
    });
    handle("rotation", angleTag, "turn", undefined, [36, 18]);
    handle("rotation", [x - ux * wheel, y - uy * wheel], "swing");
    handle("rotation", [x + ux * wheel, y + uy * wheel], "turn");
    const corner = card([1, 1]), arm = minus(corner, hub), far = Math.hypot(...arm);
    const way = far > k / 2 ? arm : minus(corner, card([-1, -1])), long = Math.hypot(...way);
    handle("scale", corner, "stretch", { way: long ? way.map(n => n / long) : heading(rotation + 45), far: Math.max(far, k / 2) }, 18).cursor("crosshair");
    handle("pivot", [x, y], "pin", size, 20).cursor("crosshair");
    board.child(grips).children(([[[x, 11], "across", "ew-resize"], [[left - 12, y], "up", "ns-resize"]] as const)
      .map(([at, action, cursor]) => instruments.grip(at, !locked.position && action, size).cursor(cursor)));
  }
  board.child(instruments.zoomBed(size, squares).left(width - 58).top(height - 32));
  return ui.ports(ui.ports(ui.fixed(width, tall, board), { output: "transform", at }),
    { output: "position", at: (height + 6 + windowHeight / 2) / tall });
}
