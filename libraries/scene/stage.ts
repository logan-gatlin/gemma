import { gp, instruments, transforms, ui, type Hand, type Tools, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { clamp, vectors } from "@gemma/core/internal.ts";
import { orbit } from "./orbit.ts";
import { coordinates, free, needed, shrink, tag, whole, windowHeight } from "./table.ts";
import { steady, type Scaled } from "@gemma/graphics/board.ts";
import { three } from "@gemma/graphics/matrices.ts";

type Hoop = readonly [Vector3, Vector3];
interface Resize { readonly axis: number; readonly way: Vector2; readonly unit: number }
interface Tag extends Resize { readonly tip: Vector2; readonly center: Vector2 }
export type Pulls = { floor: number; lift: number; resize: Resize };
interface Drag<D = unknown> extends Pick<Hand, "dx" | "dy" | "moved" | "turned"> {
  readonly config: { readonly rotation: Vector3 }; readonly data: D;
  readonly start: { readonly position: Vector3 | null; readonly rotation: Vector3 | null; readonly scale: number | Vector3 | null; readonly pivot: Vector3 | null };
}
interface Standing { readonly position: Vector3 | null; readonly rotation: Vector3 | null; readonly scale: number | Vector3 | null; readonly pivot: Vector3 | null; readonly connected: readonly string[]; readonly whole: Transform | null; readonly result: Vector3 | null }
const square = 26, width = 270, height = 7 * instruments.jack - 34, middle: Vector2 = [width / 2, height / 2 - 6], reach: Vector3 = [4, 3, 4];
const windows = [height + 6, height + 6 + instruments.jack], tall = windows[1] + windowHeight;
const ring = 76, largest = 2.2;
const { dot, minus, plus, times } = vectors, { right, up, toward } = orbit([30, 22]);
export const project = (v: Vector3): Vector2 => [dot(right, v), -dot(up, v)];

function gimbal([, y, z]: Vector3): readonly Hoop[] {
  const outer = transforms.from({ rotation: [0, 0, z] }), inner = transforms.from({ rotation: [0, y, z] });
  return [[inner.y, inner.z], [outer.z, outer.x], [[1, 0, 0], [0, 1, 0]]];
}
const around = ([from, to]: Hoop, degrees: number) => {
  const angle = degrees * Math.PI / 180;
  return plus(times(from, Math.cos(angle)), to, Math.sin(angle));
};

const turning = (i: number) => ({ config, start: { rotation }, dx, dy, turned }: Drag) => {
  if (!dx && !dy || !rotation) return {};
  const hoop = gimbal(rotation)[i], on = (degrees: number) => times(project(around(hoop, degrees)), ring);
  const hand = plus(on(rotation[i]), [dx, dy]), away = (degrees: number) => Math.hypot(...minus(on(degrees), hand)), before = config.rotation[i];
  let best = before, least = Infinity;
  for (let angle = before - 180; angle < before + 180; angle++) {
    const far = away(angle) + 0.04 * Math.abs(angle - before);
    if (far < least) [best, least] = [angle, far];
  }
  for (const way of [-1, 1]) while (away(best + way) < away(best)) best += way;
  let [low, high] = [best - 1, best + 1];
  while (high - low > 1e-4) {
    const third = (high - low) / 3;
    if (away(low + third) < away(high - third)) high -= third;
    else low += third;
  }
  return { rotation: three(j => j === i ? turned(low, before) : rotation[j]) };
};

function slide(axes: readonly [number, number]) {
  const ways = axes.map(i => project(three(j => Number(i === j)))), [a, b] = ways, area = a[0] * b[1] - a[1] * b[0];
  return ({ start: { position: from, pivot }, dx, dy, moved, data: size }: Drag<number>) => {
    if (!dx && !dy || !from || !pivot) return {};
    const unit = size / square, by = [(dx * b[1] - dy * b[0]) / area, (dy * a[0] - dx * a[1]) / area], position: [number, number, number] = [...from];
    axes.forEach((i, j) => {
      const at = position[i] + pivot[i], limit = reach[i] * size, long = Math.hypot(...ways[j]);
      if (by[j]) position[i] = moved(position[i], (clamp(at + by[j] * unit, -limit, limit) - at) * long / unit, unit / long);
    });
    return { position };
  };
}
export const actions = {
  tilt: turning(0), swivel: turning(1), roll: turning(2), floor: slide([0, 2]), lift: slide([0, 1]),
  resize({ start, dx, dy, moved, data: { axis, way, unit } }: Drag<Resize>) {
    if (typeof start.scale === "number" || !start.scale) return {};
    const scale: [number, number, number] = [...start.scale];
    scale[axis] = moved(scale[axis], dx * way[0] + dy * way[1], unit);
    return { scale };
  },
};

export function stage(face: Scaled, { position, rotation, scale, pivot, connected, whole: held, result }: Standing) {
  const present = position !== null && rotation !== null && scale !== null && pivot !== null;
  const { square: size, shown, squares } = steady(face, instruments.ruling(face.config.square, present ? needed({ position, pivot }, reach) : 0));
  const hub = present ? three(i => (position[i] + pivot[i]) / shown) : null;
  const offset = hub ? project(hub).map((v, i) => clamp(v * square, i ? 80 - height / 2 : -42, i ? height / 2 - 80 : 42) - v * square) : [0, 0];
  const px = (v: Vector3): Vector2 => {
    const [x, y] = project(v);
    return [middle[0] + offset[0] + x * square, middle[1] + offset[1] + y * square];
  };
  const { axisInk: colors, axisGlow, mint } = instruments;

  const room = instruments.face(width, height, p => {
    const { path, line } = p;
    p.opening(0, 0, width, height, { fill: "#f7f3e4" });
    let floor = "";
    for (let i = -4; i <= 4; i++) {
      if (i) floor += gp.trail([px([i, 0, -4]), px([i, 0, 4])]) + gp.trail([px([-4, 0, i]), px([4, 0, i])]);
    }
    path(floor, "#b9d3cf", 0.9);
    ([[4, 0, 0], [0, 3.6, 0], [0, 0, 4]] as const).forEach((end, i) => {
      line(...px(i === 1 ? [0, 0, 0] : times(end, -1)), ...px(end), colors[i] + "80", 1.2);
    });
  });

  const frame = instruments.face(width, tall, p => {
    whole(p, windows[0], held, true);
    coordinates(p, windows[1], result, 3);
  });

  const inside = () => gp.div().absolute().left(3).top(3).size(width - 6, height - 6).overflowHidden();
  const board = gp.div().sizeFull().relative().child(room.absolute().left(0).top(0).size(width, height));
  if (present && hub) {
    const [x, y] = px(hub), foot = px([hub[0], 0, hub[2]]);
    const hoops = gimbal(rotation), [slides, turns, sizes] = ["position", "rotation", "scale"].map(key => free(connected, key));
    const beads = hoops.map((hoop, i) => plus([x, y], project(around(hoop, rotation[i])), ring));

    const uniform: Vector3 = typeof scale === "number" ? [scale, scale, scale] : scale, k = shrink(uniform, largest);
    const basis = transforms.from({ rotation });
    const turned = transforms.from({ rotation, scale: times(uniform, k) });
    const at = (v: Vector3) => px(plus(hub, transforms.direction(turned, plus(v, pivot, -1 / shown))));
    const tags: Tag[] = [];
    for (const [axis, key] of (["x", "y", "z"] as const).entries()) {
      const ray = project(basis[key]), length = Math.hypot(...ray);
      if (length < 0.2) continue;
      const tip = at(three(j => Number(j === axis)));
      const center = [0, 18, -18, 36, -36].map((offset): Vector2 => {
        const [u, v] = plus(plus([x, y], ray, (ring + 32) / length), [-ray[1], ray[0]], offset / length);
        return [Math.max(21, Math.min(width - 21, u)), Math.max(13, Math.min(height - 36, v))];
      }).find(([u, v]) => ![...beads, foot, ...tags.map(t => t.center)].some(([a, b]) =>
        Math.abs(u - a) < 37 && Math.abs(v - b) < 21));
      if (!center) continue;
      tags.push({ axis, tip, center, way: times(ray, 1 / length), unit: 1 / (square * k * length) });
    }
    const hang = (p: Tools) => {
      const { draw, path, line } = p;
      line(...foot, x, y, "#0c1517", 4.5);
      line(...foot, x, y, instruments.low, 2);

      const hoop = (i: number, near: boolean) => {
        let d = "", open = false;
        for (let a = 0; a <= 360; a += 6) {
          const v = around(hoops[i], a), shown = dot(toward, v) >= -0.001 === near;
          if (shown) d += (open ? "L" : "M") + gp.point(plus([x, y], project(v), ring));
          open = shown;
        }
        path(d, colors[i] + (near ? "de" : "55"), near ? 2 : 1.4);
      };
      [2, 1, 0].forEach(i => hoop(i, false));

      for (let i = 0; i < 3; i++) for (const sign of [-1, 1]) {
        const corner = (m: number, n: number) => { const v: [number, number, number] = [0, 0, 0]; v[i] = sign; v[(i + 1) % 3] = m; v[(i + 2) % 3] = n; return v; };
        const normal = transforms.normal(turned, corner(0, 0));
        if (dot(toward, normal) <= 1e-6) continue;
        const outline = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)].map(at);
        draw.path(gp.trail(outline, true), {
          fill: instruments.tint("#d98d25", 0.35 * normal[1] - 0.3 * (1 - normal[2])), stroke: "#845520", strokeWidth: 1, round: true,
        });
      }
      ([[1, 0, 0], [0, 1, 0], [0, 0, 1]] as const).forEach((axis, i) => {
        const from = at([0, 0, 0]), to = at(times(axis, 1.4));
        if (Math.hypot(to[0] - from[0], to[1] - from[1]) < 1) return;
        line(...from, ...to, "#0c1517b0", 4.5);
        line(...from, ...to, axisGlow[i], 2.4);
      });
      [2, 1, 0].forEach(i => hoop(i, true));

      for (const { axis, tip, center: [cx, cy] } of tags) {
        line(...tip, cx, cy, colors[axis] + "90", 1);
        tag(p, [cx, cy], 34, uniform[axis], { ink: colors[axis], locked: !sizes });
      }
      beads.forEach((at, i) => p.bead(...at, 7, !turns, axisGlow[i]));
      p.bead(...foot, 6, !slides, "#b7c1c3");
      if (slides) p.disc(x, y, 6.5, "brass");
      else p.bead(x, y, 6.5, true, mint);
    };
    const grips = inside().child(gp.div().absolute().inset(0).onDrag(slides && ui.action("floor", size)));
    const handle = ([x, y]: Vector2, action: string | false, data?: unknown, size?: Vector2) => grips.child(instruments.grip([x - 3, y - 3], action, data, size));
    for (const { center, ...data } of tags) handle(center, sizes && "resize", data, [34, 20]);
    handle(foot, slides && "floor", size);
    beads.forEach((at, i) => handle(at, turns && ["tilt", "swivel", "roll"][i]));
    handle([x, y], slides && "lift", size);
    board.child(inside().child(instruments.face(width, height, hang).absolute().left(-3).top(-3).size(width, height)));
    board.child(frame.absolute().inset(0)).child(grips);
  } else board.child(frame.absolute().inset(0));
  board.child(instruments.zoomBed(size, squares).left(width - 60).top(height - 34));
  return ui.ports(ui.ports(ui.fixed(width, tall, board), { output: "transform", at: (windows[0] + windowHeight / 2) / tall }),
    { output: "position", at: (windows[1] + windowHeight / 2) / tall });
}
