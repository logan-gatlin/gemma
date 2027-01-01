import { gp, transforms, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { clamp, loose, plugged, spaces, typeOf, vectors } from "@gemma/core/internal.ts";
import { blank, cooled, gripLook, handle, kept, pitch, plot, scaleFor, scaleHeight } from "@gemma/graphics/board.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { moved, type Look, type Pen } from "@gemma/ui";
import { orbit } from "./orbit.ts";
import type { Placement } from "./placing.ts";
import { trackball } from "./trackball.ts";

type Hoop = readonly [Vector3, Vector3];
type Given = Partial<Placement<Vector3>>;
interface Placed { readonly transform?: Transform<3> | null; readonly position?: Vector3 | null }
const width = 282, height = 237, ring = 70, keys = ["x", "y", "z"] as const;
const { dot, minus, plus, times } = vectors, { right, up, toward } = orbit([30, 22]);
export const project = (v: Vector3): Vector2 => [dot(right, v), -dot(up, v)];
const axis = (i: number) => three(j => Number(i === j));
const distance = (a: Vector2, b: Vector2) => Math.hypot(...minus(a, b));

export function floor(p: Pen, at: (v: Vector3) => Vector2, dark = false) {
  let lines = "";
  for (let i = -4; i <= 4; i++) lines += gp.trail([at([i, 0, -4]), at([i, 0, 4])]) + gp.trail([at([-4, 0, i]), at([4, 0, i])]);
  p.path(lines, { stroke: dark ? "#2c4746" : "#b9d3cf", width: 0.9 });
  keys.forEach((stroke, i) => p.path([at(times(axis(i), i === 1 ? 0 : -4)), at(times(axis(i), 4))], { stroke, opacity: 0.45, width: 1.2 }));
}

function gimbal([, y, z]: Vector3): readonly Hoop[] {
  const outer = transforms.from({ rotation: [0, 0, z] }), inner = transforms.from({ rotation: [0, y, z] });
  return [[inner.y, inner.z], [outer.z, outer.x], [axis(0), axis(1)]];
}
const around = ([from, to]: Hoop, degrees: number) => {
  const angle = degrees * Math.PI / 180;
  return plus(times(from, Math.cos(angle)), to, Math.sin(angle));
};

function turning(rotation: Vector3, i: number, trace: (angle: number) => Vector2): Look["onDrag"] {
  if (typeOf("rotation")) return { rotation };
  const start = rotation[i], grip = trace(start);
  let near = start;
  return ({ dx, dy }) => {
    if (!dx && !dy) return { rotation };
    const hand = plus(grip, [dx, dy]), away = (angle: number) => distance(trace(angle), hand);
    let best = near, least = away(near);
    for (let delta = -180; delta < 180; delta += 5) {
      const score = away(near + delta) + 0.04 * Math.abs(delta);
      if (score < least) [best, least] = [near + delta, score];
    }
    let low = best - 6, high = best + 6;
    for (let n = 0; n < 30; n++) {
      const third = (high - low) / 3;
      if (away(low + third) < away(high - third)) high -= third;
      else low += third;
    }
    near = (low + high) / 2;
    return { rotation: rotation.with(i, moved(start, near - start, 1, { stops: 45 })) };
  };
}

function slide(position: Vector3, pivot: Vector3, square: number, second: 1 | 2): Look["onDrag"] {
  if (typeOf("position")) return { position };
  const [a, b] = [0, second].map(i => project(axis(i))), area = a[0] * b[1] - a[1] * b[0];
  return ({ dx, dy }) => {
    const shift = (i: number, by: number) => moved(position[i], by / area, square / pitch, kept(position[i], (i === 1 ? 3 : 4) * square, pivot[i]));
    return { position: position.with(0, shift(0, dx * b[1] - dy * b[0])).with(second, shift(second, dy * a[0] - dx * a[1])) };
  };
}

function cube(p: Pen, frame: Transform<3>, at: (v: Vector3) => Vector2) {
  for (let i = 0; i < 3; i++) for (const sign of [-1, 1]) {
    const corner = (a: number, b: number) => three(j => [sign, a, b][(j - i + 3) % 3]);
    const normal = spaces.normal(frame, corner(0, 0));
    if (dot(toward, normal) <= 1e-6) continue;
    const corners = [corner(-1, -1), corner(1, -1), corner(1, 1), corner(-1, 1)].map(at);
    const fill = gp.blend("#984e13", "#ffbf50", 0.38 + 0.32 * normal[1] + 0.27 * normal[2]);
    p.path(gp.trail(corners, true), { fill, stroke: "#845520", width: 1.2 });
  }
}

export function stage({ position, rotation, scale, pivot }: Given, { transform, position: result }: Placed, chosen: number, zoomTo: (square: number) => void) {
  const need = (v?: Vector3 | null) => v ? Math.max(...v.map((n, i) => Math.abs(n) / (i === 1 ? 3 : 4))) : 0;
  const gap = transform && result ? project(minus(transform.origin, result)) : [0, 0];
  const board = { width, height, ...scaleFor(chosen, Math.max(need(result), Math.abs(gap[0]) * pitch / 53, Math.abs(gap[1]) * pitch / 36)) };
  const span = pitch / Math.max(board.shown, board.least), delta = result ? times(project(result), span) : [0, 0];
  const hub: Vector2 = [width / 2 + clamp(delta[0], -40, 40), height / 2 + clamp(delta[1], -30, 30)];
  const center: Vector2 = [hub[0] - delta[0], hub[1] - delta[1]];
  return plot({ ...board, zoomTo, sheet: blank }, p => {
    floor(p, v => plus(center, project(v), pitch), cooled(p, board, "position", "rotation", "scale", "pivot") > 0.5);
    if (!position || !pivot || !rotation || scale === undefined || !transform || !result) return void p.show(null, 0, 0, width, height);
    const foot = plus(hub, project([0, -result[1], 0]), span), ground = slide(position, pivot, board.square, 2);
    p.rect(0, 0, width, height, { onDrag: ground, cursor: "grab" });
    p.path([foot, hub], { stroke: "steel", width: 3 });
    const hoops = gimbal(rotation);
    const band = (near: boolean) => hoops.forEach((hoop, i) => {
      let path = "", open = false;
      for (let angle = 0; angle <= 360; angle += 5) {
        const v = around(hoop, angle), here = dot(toward, v) >= 0 === near;
        if (here) path += (open ? "L" : "M") + gp.point(plus(hub, project(v), ring));
        open = here;
      }
      if (path) p.path(path, { stroke: keys[i], width: near ? 2 : 1.3, opacity: near ? 0.86 : 0.33 });
    });
    const values: Vector3 = typeof scale === "number" ? [scale, scale, scale] : scale;
    const unit = Math.min(pitch, 44 / Math.hypot(...values));
    const origin = plus(center, project(transform.origin), span), at = (v: Vector3) => plus(origin, project(spaces.direction(transform, v)), unit);
    band(false);
    cube(p, transform, at);
    band(true);
    p.circle(...hub, ring, plugged("rotation") ? { onPress: false } : { fill: "handle", opacity: 0, cursor: "grab", onDrag: { rotation: trackball(rotation, ring) } });
    const spots = [hub], clear = (v: Vector2) => spots.every(s => distance(s, v) >= 17);
    const grips: (() => void)[] = [];
    const grip = (v: Vector2, onDrag: Look["onDrag"], dot = "bright", square = false) => {
      spots.push(v);
      grips.push(() => {
        if (square) {
          const opacity = loose("scale");
          p.rect(v[0] - 6, v[1] - 6, 12, 12, gripLook(11, { radius: 2, onDrag, opacity }));
          p.circle(...v, 2.5, { fill: dot, opacity });
        } else handle(p, v, { onDrag, dot });
      });
    };
    hoops.forEach((hoop, i) => {
      for (const side of [1, -1]) {
        const trace = (angle: number) => plus(hub, project(around(hoop, angle)), ring * side), bead = trace(rotation[i]);
        if (!clear(bead)) continue;
        grip(bead, turning(rotation, i, trace), keys[i]);
        break;
      }
    });
    if (clear(foot)) grip(foot, ground);
    const basis = transforms.from({ rotation });
    keys.forEach((key, i) => {
      const ray = project(basis[key]), length = Math.hypot(...ray);
      if (length < 0.2) return;
      for (const side of [1, -1]) {
        const way = times(ray, (values[i] < 0 ? -side : side) / length), tip = at(times(axis(i), side));
        const end = [15, 32, 49].map(by => plus(tip, way, by)).find(([x, y]) => x > 12 && x < width - 12 && y > 12 && y < height - 12 && clear([x, y]));
        if (!end) continue;
        p.path([tip, end], { stroke: key, width: 2, opacity: loose("scale") });
        grip(end, typeOf("scale") ? { scale } : ({ dx, dy }) => {
          const next = moved(values[i], dot([dx, dy], way) * Math.sign(values[i] || 1), 1 / (unit * length));
          return { scale: typeof scale === "number" ? next : scale.with(i, next) };
        }, key, true);
        break;
      }
    });
    for (const draw of grips) draw();
    const onDrag = slide(position, pivot, board.square, 1);
    p.circle(...hub, 9, { fill: "brass", lift: 1, opacity: loose("position") });
    handle(p, hub, { cross: true, onDrag });
  }).ports({ output: "transform", at: height / 2 / (height + scaleHeight) });
}
