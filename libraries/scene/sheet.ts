import { gp, transforms, type Handler, type Sets, type Transform, type Vector2 } from "@gemma/core";
import { each, loose, typeOf, vectors } from "@gemma/core/internal.ts";
import { moved, type Pen } from "@gemma/ui";
import { cooled, gripLook, handle, kept, pitch, plot, scaleFor, scaleHeight, view } from "@gemma/graphics/board.ts";
import type { Placement } from "./placing.ts";

type Given = Partial<Placement<Vector2>>;
interface Result { readonly transform?: Transform<2> | null; readonly position?: Vector2 | null }
const { plus, minus, dot, times } = vectors, { abs, hypot, max } = Math;
const width = 264, height = 206, radius = 52, room = [width / 2, height / 2].map(n => n - radius - 24);
const screen = ([x, y]: Vector2): Vector2 => [x, -y];
const ticks = Array.from({ length: 24 }, (_, i) => screen(transforms.from({ rotation: i * 15 }).x));

function pin(frame: Transform<2>, result: Vector2, slide: Handler, unit: number, initial: Pick<Given, "position" | "pivot">): Handler {
  const inverse = transforms.inverse(frame);
  if (!inverse || ["position", "rotation", "scale", "pivot"].some(name => typeOf(name))) return slide;
  return ({ dx, dy }) => {
    if (!dx && !dy) return initial;
    const position = each(result, (n, i) => moved(n, i ? -dy : dx, unit, kept(n, room[i] * unit)));
    const pivot = transforms.join(inverse, transforms.from({ position })).origin;
    const tidy = (n: number) => Number(n.toPrecision(12));
    return { pivot: each(pivot, tidy), position: each(minus(position, pivot), tidy) };
  };
}

function dial(p: Pen, center: Vector2) {
  const ring = gp.oval(center, radius), opacity = loose("rotation");
  p.path(ring, { stroke: "#738084", width: 10, opacity });
  p.path(ring, { stroke: "#fdfbf1", width: 8, opacity });
  const marks = ticks.map((way, i) => gp.trail([plus(center, way, radius - 4), plus(center, way, radius + (i % 3 ? -1 : 3))])).join("");
  p.path(marks, { stroke: typeOf("rotation") ? "quiet" : "#54656a" });
}

function turn(p: Pen, center: Vector2, rotation: number, axis: Vector2, side: number) {
  const arm = times(axis, radius * side), at = plus(center, arm);
  let near = rotation;
  const onDrag: Handler | Sets = typeOf("rotation") ? { rotation } : ({ dx, dy }) => {
    if (!dx && !dy) return { rotation };
    const [x, y] = plus(arm, [dx, dy]);
    const angle = Math.atan2(-y * side, x * side) * 180 / Math.PI;
    near = angle + 360 * Math.round((near - angle) / 360);
    return { rotation: moved(rotation, near - rotation, 1, { stops: 45 }) };
  };
  handle(p, at, { r: 7, dot: side > 0 ? "x" : "bright", port: "rotation", onDrag });
  return at;
}

function sample(p: Pen, center: Vector2, hub: Vector2, frame: Transform<2>, value: number | Vector2, rotation: number, pivot: Vector2, zoom: number) {
  const orientation = transforms.from({ rotation }), directions = [screen(orientation.x), screen(orientation.y)];
  const scale: Vector2 = typeof value === "number" ? [value, value] : value;
  const step = Math.min(pitch, (radius - 14) / hypot(...scale)), axes = [frame.x, frame.y].map(v => times(screen(v), step));
  const at = (x: number, y: number) => plus(plus(center, axes[0], x), axes[1], y);
  p.path(gp.trail([at(-1, -1), at(1, -1), at(1, 1), at(-1, 1)], true), { stroke: "#895617", fill: "#eb9f334d", width: 2 });
  const colors = ["x", "y"];
  for (const [i, color] of colors.entries()) {
    const axis = axes[i], way = vectors.unit(axis), end = plus(center, axis);
    if (way) {
      const head = Math.min(7, hypot(...axis)), base = plus(end, way, -head), normal = [-way[1], way[0]];
      p.path([center, plus(end, way, -head / 2)], { stroke: color, width: 2.4 });
      p.path(gp.trail([end, plus(base, normal, head / 2), plus(base, normal, -head / 2)], true), color);
    }
  }
  const occupied = [hub, ...[-1, 1].map(side => turn(p, hub, rotation, directions[0], side))];
  const clear = (point: Vector2) => occupied.every(other => hypot(...minus(point, other)) >= 16);
  const sides = pivot.map((n, i) => n > 0 || !n && abs(scale[1 - i]) * step < 12 ? -1 : 1);
  const corner = at(sides[0], sides[1]), arm = minus(corner, hub), showCorner = clear(corner);
  for (const [i, color] of colors.entries()) {
    const side = pivot[i] < 0 ? 1 : -1, grip = plus(center, axes[i], side), factor = side * step - pivot[i] * zoom;
    if (!clear(grip) || showCorner && hypot(...minus(grip, corner)) < 14) continue;
    occupied.push(grip);
    const onDrag: Handler | Sets = typeOf("scale") ? { scale: value } : ({ dx, dy }) => ({ scale: dx || dy ? scale.with(i, moved(scale[i], dot([dx, dy], directions[i]), 1 / factor)) : value });
    handle(p, grip, { dot: color, onDrag, r: 5.5, hitRadius: 10, opacity: loose("scale") });
  }
  const main = abs(scale[0]) >= abs(scale[1]) ? scale[0] : scale[1], far = hypot(...arm), way = vectors.unit(arm);
  if (!way || !showCorner) return;
  const onDrag: Handler | Sets = typeOf("scale") ? { scale: value } : ({ dx, dy }) => {
    if (!dx && !dy) return { scale: value };
    const next = moved(main, dot([dx, dy], way), main / far);
    return { scale: typeof value === "number" ? next : each(scale, n => Number((n * next / main).toPrecision(12))) };
  };
  p.rect(corner[0] - 6, corner[1] - 6, 12, 12, gripLook(11, { color: "#e4e8e4", radius: 2, onDrag, cursor: "crosshair", opacity: loose("scale") }));
}

export function sheet({ position, rotation, scale, pivot }: Given, { transform, position: result }: Result, chosen: number, zoomTo: (square: number) => void) {
  const need = (at: Vector2 | null | undefined) => at ? max(...at.map((n, i) => abs(n) * pitch / room[i])) : 0;
  const board = { width, height, zoomTo, ...scaleFor(chosen, max(need(result), need(transform?.origin))) };
  const { at, scale: zoom } = view({ ...board, shown: max(board.shown, board.least) }), unit = board.square / pitch;
  return plot(board, p => {
    if (!position || !pivot || rotation === undefined || scale === undefined || !transform || !result) return void p.show(null, 0, 0, width, height);
    const cold = cooled(p, board, "position", "rotation", "scale", "pivot");
    if (cold) {
      let grid = "";
      for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 1V${height}`;
      for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M1 ${y}H${width - 1}`;
      p.path(grid, { stroke: "#2c4746", width: 0.8, opacity: cold });
    }
    const hub = at(result), [x, y] = hub, origin = at(transform.origin);
    const slide = (key: "pivot" | "position", axis?: number): Handler => ({ dx, dy }) => {
      const [place, offset] = key === "pivot" ? [pivot, position] : [position, pivot];
      return { [key]: each(place, (n, i) => axis === 1 - i ? n : moved(n, i ? -dy : dx, unit, kept(n, room[i] * unit, offset[i]))) };
    };
    p.rect(0, 0, width, height, { cursor: "grab", onDrag: typeOf("position") ? { position } : slide("position") });
    const free = loose("position");
    if (free < 1) p.path([[x, 12], hub, [12, y]], { stroke: "quiet", opacity: 1 - free });
    p.path([[x, 12], hub, [12, y]], { stroke: "steel", width: 3, opacity: free });
    for (const i of [0, 1]) {
      const [a, b] = i ? [12, y] : [x, 12], onDrag = typeOf("position") ? { position } : slide("position", i), cursor = i ? "ns-resize" : "ew-resize";
      p.rect(a - (i ? 7 : 11), b - (i ? 11 : 7), i ? 14 : 22, i ? 22 : 14, gripLook(12, { radius: 3, onDrag, cursor }));
      p.path(i ? `M${a - 4} ${b}h8` : `M${a} ${b - 4}v8`, { stroke: "bright", width: 2, opacity: free });
    }
    dial(p, hub);
    sample(p, origin, hub, transform, scale, rotation, pivot, zoom);
    const onDrag = typeOf("pivot") ? { pivot } : pin(transform, result, slide("pivot"), unit, { position, pivot });
    p.circle(x, y, 9, { fill: "brass", lift: 1, opacity: loose("pivot") });
    handle(p, hub, { cross: true, port: "pivot", onDrag, cursor: "crosshair" });
  }).ports({ output: "transform", at: height / 2 / (height + scaleHeight) });
}
