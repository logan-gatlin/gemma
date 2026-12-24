import { array, color, number, optional, struct, transforms, union, vector } from "@gemma/core";
import { transform } from "@gemma/graphics";
import { positionOf } from "@gemma/motion/elements.js";
import { limit } from "./layouts.js";

const { abs, atan2, hypot, max, min, PI } = Math;
const clamp = n => max(0, min(1, n));

const point = union(number(), array(number()));
export const spot = union(point, struct({
  position: point, rotation: optional(union(number(), vector(3))), scale: optional(union(number(), vector(2), vector(3))),
  color: optional(color()), opacity: optional(number()),
}, "place"));
export const whole = { position: vector(3), rotation: vector(3), scale: vector(3), color: color(4), opacity: number() };

export const placeOf = ({ position, rotation = 0, scale = 1, color, opacity = 1 }) => ({
  position: positionOf(position), rotation: typeof rotation === "number" ? [0, 0, rotation] : rotation,
  scale: typeof scale === "number" ? [scale, scale, scale] : [scale[0], scale[1], scale[2] ?? 1],
  color: color ? [color[0], color[1], color[2], clamp(color[3] ?? 1)] : [0, 0, 0, 0], opacity: clamp(opacity),
});

const known = new WeakMap();
export function placesOf(elements) {
  if (!known.has(elements)) known.set(elements, elements.map(element => placeOf(element?.position === undefined ? { position: element } : element)));
  return known.get(elements);
}

const each = ([a, b, c], turn) => [turn(a, 0), turn(b, 1), turn(c, 2)];
const within = ([a, b, c], most) => abs(a) < most && abs(b) < most && abs(c) < most;
export function faultOf(places) {
  if (places.length > limit) return "At most " + limit.toLocaleString("en");
  if (places.some(({ position }) => !position)) return "No position";
  if (!places.every(({ position, scale }) => within(position, 1e30) && within(scale, 1e15))) return "Too large";
}

export function part({ position, rotation, scale, color: [r, g, b, a], opacity }, share) {
  const toward = (n, rest) => rest + (n - rest) * share;
  return {
    position: each(position, n => n * share), rotation: each(rotation, n => n * share),
    scale: each(scale, n => n < 0 ? toward(n, 1) : max(0, toward(n, 1))),
    color: [r, g, b, a * clamp(share)], opacity: clamp(toward(opacity, 1)),
  };
}

const still = ([a, b, c]) => !a && !b && !c;
function turned(own, by) {
  if (still(by)) return own;
  if (still(own)) return by;
  const { x, y, z } = transforms.join(transforms.from({ rotation: own }), transforms.from({ rotation: by })), level = hypot(y[2], z[2]);
  const angles = level > 1e-9 ? [atan2(y[2], z[2]), atan2(-x[2], level), atan2(x[1], x[0])] : [atan2(-z[1], y[1]), atan2(-x[2], level), 0];
  return angles.map(n => n * 180 / PI);
}

function painted([r, g, b, a], [u, v, w, over]) {
  const all = over + a * (1 - over), share = all && over / all;
  return [r + (u - r) * share, g + (v - g) * share, b + (w - b) * share, all];
}

let last = { rotation: [0, 0, 0], way: transforms.from({ rotation: [0, 0, 0] }) };
function wayOf(rotation) {
  const [a, b, c] = last.rotation;
  if (rotation[0] !== a || rotation[1] !== b || rotation[2] !== c) last = { rotation, way: transforms.from({ rotation }) };
  return last.way;
}
const carried = ({ x, y, z }, [a, b, c], [u, v, w]) => [
  a + x[0] * u + y[0] * v + z[0] * w, b + x[1] * u + y[1] * v + z[1] * w, c + x[2] * u + y[2] * v + z[2] * w,
];

export const joined = (own, by) => ({
  position: carried(wayOf(own.rotation), own.position, by.position), rotation: turned(own.rotation, by.rotation),
  scale: each(own.scale, (n, axis) => n * by.scale[axis]), color: painted(own.color, by.color), opacity: own.opacity * by.opacity,
});

export function standing({ position, rotation, scale: [u, v, w] }, [a, b, c]) {
  const way = wayOf(rotation), { x, y, z } = way;
  return { x: x.map(n => n * u), y: y.map(n => n * v), z: z.map(n => n * w), origin: carried(way, position, [a * u, b * v, c * w]) };
}

export function drawnAt({ layers }, { x, y, origin }, [r, g, b, share], opacity) {
  if (!opacity || x[0] * y[1] === x[1] * y[0]) return [];
  const mix = ([u, v, w, a]) => [u + (r - u) * share, v + (g - v) * share, w + (b - w) * share, a * opacity];
  const paint = value => !share && opacity === 1 ? value : Array.isArray(value) ? mix(value)
    : { ...value, stops: value.stops.map(([at, ...rest]) => [at, ...mix(rest)]) };
  return transform({ layers }, [x[0], x[1], y[0], y[1], origin[0], origin[1]]).layers.map(({ path, fill, stroke }) => ({
    path, ...(fill && { fill: paint(fill) }), ...(stroke && { stroke: { ...stroke, paint: paint(stroke.paint) } }),
  }));
}
