import { transforms, type Points, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { atMost, memo, spaces, vectors } from "@gemma/core/internal.ts";
import { positionOf, type Location, type Place } from "@gemma/motion/elements.ts";
import { numbersOf } from "./moved.ts";
import { bounded, isTable } from "./places.ts";

export type Point = Vector2 | Vector3;
export type Seat = Point | Transform | { readonly position: Point; readonly rotation?: number | Vector3; readonly scale?: number | Point };
type List = Points<Place> | readonly (Location | null | undefined)[];
export type Targets = Location | List;
const { atan2, cos, hypot, sin } = Math, { cross, dot, minus, plus, unit } = vectors;

export const several = (target: Targets): target is List => Array.isArray(target) ? typeof target[0] !== "number" : isTable(target);
function points(targets: List) {
  atMost(targets.length, 1000, "targets");
  if (isTable(targets)) {
    const data = numbersOf(targets, "position"), step = data.length / targets.length;
    return Array.from({ length: targets.length }, (_, i) => step === 3
      ? [data[3 * i], data[3 * i + 1], data[3 * i + 2]] as const : [data[2 * i], data[2 * i + 1]] as const);
  }
  return targets.flatMap(item => item ? ["position" in item ? item.position : item] : []);
}

const targetsOf = memo((target: Targets) => {
  const source = several(target) ? points(target) : ["position" in target ? target.position : target], deep = source.some(p => p.length === 3);
  const goals = source.flatMap(p => {
    const point = positionOf(p);
    return point ? [bounded({ position: point }).position] : [];
  });
  return { deep, goals };
});

function nearest(goals: Vector3[], at: Vector3, deep: boolean) {
  let best: Vector3 | undefined, least = Infinity;
  for (const goal of goals) {
    const x = goal[0] - at[0], y = goal[1] - at[1], z = deep ? goal[2] - at[2] : 0, d = x * x + y * y + z * z;
    if (d < least) best = goal, least = d;
  }
  return best;
}

function level({ x, y }: Transform, [dx, dy]: Vector3, strength: number) {
  let [a, b] = x;
  if (!a && !b) a = y[1], b = -y[0];
  const far = hypot(a, b) * hypot(dx, dy);
  if (!far) return;
  let c = (a * dx + b * dy) / far, s = (a * dy - b * dx) / far + 0;
  if (strength !== 1) {
    const angle = atan2(s, c) * strength;
    c = cos(angle);
    s = sin(angle);
  }
  return { x: [c, s], y: [-s, c], origin: [0, 0] } as const;
}

function ease(by: number[], share: number) {
  let a = by[5] - by[7], b = by[6] - by[2], c = by[1] - by[3];
  const cosine = (by[0] + by[4] + by[8] - 1) / 2, sine = hypot(a, b, c) / 2, angle = atan2(sine, cosine) * share;
  if (cosine < 0) {
    const k = by[0] > by[4] && by[0] > by[8] ? 0 : by[4] > by[8] ? 1 : 2, turn = k === 0 ? a : k === 1 ? b : c, sign = turn < 0 ? -1 : 1;
    a = sign * (by[k] + by[3 * k]), b = sign * (by[3 + k] + by[3 * k + 1]), c = sign * (by[6 + k] + by[3 * k + 2]);
    if (k === 0) a -= sign * 2 * cosine;
    else if (k === 1) b -= sign * 2 * cosine;
    else c -= sign * 2 * cosine;
  }
  const long = hypot(a, b, c);
  if (!long) return [1, 0, 0, 0, 1, 0, 0, 0, 1];
  a /= long, b /= long, c /= long;
  const s = sin(angle), t = cos(angle), u = 1 - t;
  by[0] = a * a * u + t, by[1] = a * b * u + c * s, by[2] = a * c * u - b * s;
  by[3] = a * b * u - c * s, by[4] = b * b * u + t, by[5] = b * c * u + a * s;
  by[6] = a * c * u + b * s, by[7] = b * c * u - a * s, by[8] = c * c * u + t;
  return by;
}

function ahead({ x, y, z }: Transform<3>, delta: Vector3, strength: number, before?: Vector3) {
  const direction = unit(delta);
  if (!direction) return;
  const front = unit(z) ?? unit(cross(x, y)) ?? [0, 0, 1];
  const across = (v: Vector3, normal: Vector3) => unit(plus(v, normal, -dot(v, normal)));
  const up = across(y, front) ?? cross(front, across(x, front) ?? [1, 0, 0]), right = cross(up, front);
  const flat = hypot(direction[0], direction[2]);
  const side: Vector3 = flat > 1e-6 ? [direction[2] / flat, 0, -direction[0] / flat] : across(before ?? right, direction) ?? across(front, direction) ?? [1, 0, 0];
  const high = cross(direction, side);
  const matrix = [0, 1, 2].flatMap(i => [0, 1, 2].map(k => side[k] * right[i] + high[k] * up[i] + direction[k] * front[i]));
  const [a, b, c, d, e, f, g, h, i] = strength === 1 ? matrix : ease(matrix, strength);
  return { side, turn: { x: [a, b, c], y: [d, e, f], z: [g, h, i], origin: [0, 0, 0] } as const };
}

export function face(place: Seat | undefined, target: Targets, strength: number, before?: Vector3) {
  const base = place && "origin" in place ? place : transforms.from(place && "position" in place ? place : { position: place });
  const { deep, goals } = targetsOf(target), solid = spaces.solid(base), frame = deep ? solid : base;
  const goal = nearest(goals, solid.origin, deep);
  const delta = strength && goal ? minus(goal, solid.origin) : null;
  const move = delta && deep ? ahead(solid, delta, strength, before) : undefined;
  const turn = deep ? move?.turn : delta && level(frame, delta, strength);
  const transform = turn ? { ...transforms.join(turn, frame), origin: frame.origin } as Transform : frame;
  return { transform, side: move?.side, goal, deep, goals, strength };
}
