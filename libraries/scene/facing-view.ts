import { gp, type Handler, type Vector2, type Vector3 } from "@gemma/core";
import { choice, clamp, loose, spaces, typeOf, vectors } from "@gemma/core/internal.ts";
import { handle } from "@gemma/graphics/board.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { canvas, moved, roundUp, steady, travel, type Pen } from "@gemma/ui";
import type { face, Point } from "./facing.ts";
import { axisGlow, front, orbit, shade, spin, type Orbit } from "./orbit.ts";

interface Dart { readonly at: Vector3; readonly ahead: Vector3; readonly up: Vector3; readonly share: number }
export const width = 300;
const height = 232, middle: Vector2 = [width / 2, height / 2], pitch = 20, rim = 26, modes = choice("Flat", "Space");
const { abs, hypot, max, min, round } = Math, { cross, dot, minus, plus, times, unit } = vectors;

const fins = [[0.95, 0], [-0.95, 0], [0, 0.8], [0, -0.8]];
function dart(p: Pen, { at, ahead, up, share }: Dart, r: number, eye: ReturnType<typeof orbit>, place: (v: Vector3) => Vector2, scale: number) {
  const side = cross(up, ahead), corner = (a: number, b: number, c: number) => plus(plus(plus(at, ahead, a * r / scale), side, b * r / scale), up, c * r / scale);
  const tip = corner(1.4, 0, 0), notch = corner(-0.35, 0, 0), across = dot(side, eye.toward), above = dot(up, eye.toward), whole = hypot(across, above) || 1;
  const leaning = ([b, c]: readonly number[]) => b * across + c * above;
  for (const [b, c] of fins.toSorted((one, two) => leaning(one) - leaning(two))) {
    const [flat, turn] = b ? [up, above] : [side, across], wide = clamp((abs(turn) / whole - 0.35) / 0.3);
    if (!wide) continue;
    const fill = gp.blend("#46565a", shade(eye.look(times(flat, turn < 0 ? -1 : 1))), 0.15 + 0.85 * share);
    p.path(gp.trail([tip, corner(-0.9, b * wide, c * wide), notch].map(place), true), { fill, stroke: fill, width: 0.6 });
  }
}

function floorAt(center: Vector3, level: number, square: number, place: (v: Vector3) => Vector2) {
  const [x, z] = [center[0], center[2]].map(n => round(n / square) * square);
  return Array.from({ length: 11 }, (_, i) => (i - 5) * square).map(n =>
    gp.trail([place([x + n, level, z - 5 * square]), place([x + n, level, z + 5 * square])]) + gp.trail([place([x - 5 * square, level, z + n]), place([x + 5 * square, level, z + n])])).join("");
}

function ring(p: Pen, [x, y]: Vector2, wired: boolean, small: boolean) {
  const stroke = wired ? "cable" : "hand";
  p.circle(x, y, small ? 6 : 12, { stroke, width: 1.6 });
  if (wired) p.circle(x, y, small ? 2 : 3.5, stroke);
}

export function scene(node: Orbit, given: ReturnType<typeof face> | null, target: Point | null) {
  if (!given) return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.show(null, 8, 8, width - 16, height - 16);
  });
  const { transform, deep, goals, goal: focus, strength: share } = given, wired = !!typeOf("target"), eye = deep ? orbit(node.view) : front;
  const { origin: base, x, y, z } = spaces.solid(transform), level = base[1], ahead = unit<Vector3>(deep ? z : [x[0], x[1], 0]);
  const up: Vector3 = deep ? y : [0, 0, 1], high = ahead && unit(plus(up, ahead, -dot(up, ahead)));
  const needs = (points: readonly Vector3[]) => points.reduce((n, at) => {
    const away = minus(at, base);
    return max(n, abs(dot(away, eye.right)) / (middle[0] - rim), abs(dot(away, eye.up)) / (middle[1] - rim), 0.75 * hypot(...away) / middle[1]);
  }, 0);
  const need = needs(deep ? goals.flatMap(([x, y, z]): Vector3[] => [[x, y, z], [x, level, z]]) : goals);
  const square = steady(roundUp(need ? need * pitch : 50)), scale = pitch / travel("square", square);
  const center = steady(three(k => round(base[k] / square) * square)), hub = three(k => travel("center" + k, center[k]));
  const place = (v: Vector3): Vector2 => {
    const away = minus(v, hub);
    return [middle[0] + scale * dot(away, eye.right), middle[1] - scale * dot(away, eye.up)];
  };
  const step = 1 / scale, r = 19;
  const seen = (spot: Vector2) => gp.within(spot, { width, height }, 14);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass", () => {
      if (deep) {
        p.path(floorAt(hub, level, square, place), { stroke: "#2c4746", width: 0.8, opacity: min(1, 0.25 + 2 * abs(eye.toward[1])) });
        p.rect(0, 0, width, height, { cursor: "grab", onDrag: spin(node) });
      } else {
        const [x, y] = place([0, 0, 0]);
        let grid = "";
        for (let u = middle[0] % pitch + (x - middle[0]) % pitch; u < width; u += pitch) grid += `M${u} 2V${height - 2}`;
        for (let v = middle[1] % pitch + (y - middle[1]) % pitch; v < height; v += pitch) grid += `M2 ${v}H${width - 2}`;
        p.path(grid, { stroke: "#2c4746", width: 0.8 });
      }
      if (ahead && high) {
        if (share && focus) {
          const from = place(plus(base, ahead, 1.5 * r / scale)), to = place(focus), way = unit(minus(to, from));
          if (way && hypot(...minus(to, from)) > 16) p.path([from, plus(to, way, -14)], { stroke: "cable", width: 1, opacity: 0.22 * share });
        }
        dart(p, { at: base, ahead, up: high, share }, r, eye, place, scale);
      }
      const small = goals.length > 12;
      for (const goal of goals) {
        const spot = seen(place(goal)), foot = place([goal[0], level, goal[2]]);
        if (deep && !small && foot[1] < height - 4) p.path([foot, spot], { stroke: "steel", width: wired ? 1.6 : 3, opacity: wired ? 0.6 : 1 });
        ring(p, spot, wired, small);
      }
      p.path(`M12 ${height - 15}v4h${pitch}v-4`, { stroke: "quiet", width: 1.3 });
      p.show(square, 38, height - 22, 68, 17, { color: "quiet", align: "start", size: 11 });
      if (deep) axisGlow.forEach((stroke, i) => p.path([[width - 26, height - 24], [width - 26 + 15 * eye.right[i], height - 24 - 15 * eye.up[i]]], { stroke, width: 2 }));
    });
    if (!loose("target") || wired || !target || !goals.length) return;
    const [goal] = goals, spot = seen(place(goal));
    if (!deep) return handle(p, spot, { dot: "hand", hitRadius: 14, onDrag: ({ dx, dy }) => ({ target: dx || dy ? [moved(target[0], dx, step), moved(target[1], -dy, step)] : target }) });
    const slope = hypot(eye.up[0], eye.up[2]), over = (x: number, z: number) => [x, z].map((n, k) => moved(goal[2 * k], n, step));
    const glide: Handler = ({ dx, dy }) => {
      if (!dx && !dy) return { target };
      const back = -dy / slope / slope, [x, z] = over(dx * eye.right[0] + back * eye.up[0], dx * eye.right[2] + back * eye.up[2]);
      return { target: [x, goal[1], z] };
    };
    const raise: Handler = ({ dx, dy }) => {
      if (!dx && !dy) return { target };
      const [x, z] = over(dx * eye.right[0], dx * eye.right[2]);
      return { target: [x, moved(goal[1], -dy / eye.up[1], step), z] };
    };
    const foot = place([goal[0], level, goal[2]]), steep = eye.up[1] < 0.35;
    if (slope > 0.2 && hypot(...minus(foot, spot)) > 17) handle(p, seen(foot), { r: 5, dot: "hand", onDrag: glide });
    handle(p, spot, { dot: "hand", hitRadius: 14, onDrag: steep ? glide : raise });
  });
}

export function modeKeys(target: Vector2 | Vector3) {
  return canvas(width, 34, p => p.show(target.length === 3 ? "Space" : "Flat", 0, 0, width, 34, { type: modes, id: "mode", onPress: ({ value }) => ({
    target: value === "Flat" ? target.slice(0, 2) : target.length === 3 ? target : [...target, 0],
  }) }));
}
