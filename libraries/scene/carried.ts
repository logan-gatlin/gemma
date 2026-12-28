import type { Transform, Vector2, Vector3 } from "@gemma/core";
import { atMost, rangeOf, spaces, transforms, vectors } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { fits, floats, isColumn, type Column } from "@gemma/graphics/pass.ts";
import { least as crowd } from "@gemma/motion/weights.ts";
import { told } from "./dots.ts";
import { columnOf } from "./internal.ts";
import { boxIn, loosened, sizeIn, spanned } from "./laid.ts";
import { numbersOf } from "./moved.ts";
import { angles, axes, run, steps, threeOf } from "./on-card.ts";
import { anglesOf, changed, has, most, reach, seatsOf, usable, type Settled } from "./places.ts";
import { rowOf, spanOf } from "./recipe.ts";

type Way = readonly [x: Vector3, y: Vector3, z: Vector3];
interface Carry { readonly way: Way; readonly origin: Vector3; readonly flip: Vector3; readonly turns: boolean; readonly sizes: boolean }
const { abs, hypot, max, min, sqrt } = Math, { cross, dot } = vectors, thin = 1e-6, even = 1e-12;

const names = ["ax", "ay", "az", "bx", "by", "bz", "cx", "cy", "cz", "ox", "oy", "oz", "u", "v", "w"];
const way = `mat3x3f(${["a", "b", "c"].map(k => `vec3f(${["x", "y", "z"].map(n => `settings.${k}${n}`).join(", ")})`).join(", ")})`;
const moving = steps(names, ["position"], ["out"], `  let at = ${way} * ${threeOf("position", "3u * i")} + vec3f(settings.ox, settings.oy, settings.oz);
  for (var k = 0u; k < 3u; k++) { out[3u * i + k] = at[k]; }`);
const turning = (turns: boolean, sizes: boolean) => steps(names, ["rotation", "scale"], [...turns ? ["turn"] : [], ...sizes ? ["size"] : []], `  let own = ${way} * axes(or(${threeOf("rotation", "3u * i")}, vec3f(0)));
  let a = own[0] * settings.u;
  let b = own[1] * settings.v;
  let c = own[2] * settings.w;
  let whole = max(length(a) + length(b) + length(c), 1e-30);
  let x = unit(a / whole, unit(cross(b / whole, c / whole), vec3f(1, 0, 0)));
  let y = unit(b / whole - x * dot(b / whole, x), unit(cross(c / whole, x), unit(vec3f(0, 1, 0) - x * x.y, vec3f(0, 0, 1))));
  let z = cross(x, y);${turns ? `
  let turned = angles(mat3x3f(x, y, z));
  for (var k = 0u; k < 3u; k++) { turn[3u * i + k] = turned[k]; }` : ""}${sizes ? `
  let sized = ${threeOf("scale", "3u * i")} * vec3f(settings.u * dot(a, x), settings.v * dot(b, y), settings.w * dot(c, z));
  for (var k = 0u; k < 3u; k++) { size[3u * i + k] = sized[k]; }` : ""}`, `${axes}
${angles}
fn unit(v: vec3f, other: vec3f) -> vec3f {
  let long = length(v);
  return select(other, v / max(long, 1e-30), long > ${thin});
}`);
foresee(() => [moving, turning(true, true), turning(true, false), turning(false, true)]);

function carryOf(by: Transform, plain: boolean): Carry {
  const { x, y, z, origin } = spaces.solid(by), way: Way = [x, y, z], turned = dot(x, cross(y, z)) < 0;
  const facing = three(k => way[k][k] / (hypot(...way[k]) || 1)), back = turned ? facing.indexOf(min(...facing)) : -1, flip = three(k => k === back ? -1 : 1);
  const long = max(...way.flat().map(abs)), straight = way.every((axis, k) => axis.every((n, i) => i === k ? n * flip[k] > 0 : abs(n) <= even * long));
  const alike = straight && back < 0 && way.every((axis, k) => abs(axis[k] - x[0]) <= even * long);
  const firm = back < 0 && way.every((a, k) => way.every((b, i) => abs(dot(a, b) - Number(i === k)) <= even));
  return { way, origin, flip, turns: !(alike || straight && plain), sizes: !firm };
}

function stretch(way: Way): Vector2 {
  const longs = way.map(axis => hypot(...axis)), square = way.every((a, k) => way.every((b, i) => i === k || abs(dot(a, b)) <= even * longs[i] * longs[k]));
  if (square) return rangeOf(longs);
  const [x, y, z] = way, back = transforms.inverse({ x, y, z, origin: [0, 0, 0] });
  return [back ? 1 / hypot(...back.x, ...back.y, ...(back as Transform<3>).z) : 0, hypot(...longs)];
}

function carriedOnCard(places: Settled, by: Transform, { way, origin, flip, turns, sizes }: Carry) {
  const { length } = places, position = columnOf(places, "position"), rotation = columnOf(places, "rotation"), scale = columnOf(places, "scale");
  const box = spanOf(boxIn(places), rowOf(by)), [low, high] = stretch(way), spans = sizeIn(scale, length).spans.map((span, k) => rangeOf(span.flatMap(n => [low * n * flip[k], high * n * flip[k]])));
  const { longest, ...size } = spanned(spans), numbers = [...way.flat(), ...origin, ...flip];
  if (!box || max(...box.flat().map(abs)) >= reach.position || longest >= reach.scale) return null;
  const { turn, size: sized } = turns || sizes ? run(turning(turns, sizes), length, numbers, [floats(rotation), floats(scale)], { ...turns && { turn: 3 * length }, ...sizes && { size: 3 * length } } as Readonly<Record<"turn" | "size", number>>) : {} as { readonly turn?: Column; readonly size?: Column };
  return {
    position: told(run(moving, length, numbers, [floats(position)], { out: 3 * length }).out, { box, loose: loosened(position) }),
    ...turn && { rotation: told(turn, { loose: 1 }) }, ...sized && { scale: told(sized, { ...size, loose: loosened(scale) }) },
  };
}

const ways = new Float64Array(9), turned = new Float64Array(9);
function unit(at: number, a: number, b: number, c: number) {
  const long = sqrt(a * a + b * b + c * c), free = long > thin;
  if (free) turned[at] = a / long, turned[at + 1] = b / long, turned[at + 2] = c / long;
  return free;
}
function carriedHere(places: Settled, { way, origin: [k, l, m], flip: [u, v, w], turns, sizes }: Carry) {
  const { length } = places, [[p0, p1, p2], [q0, q1, q2], [r0, r1, r2]] = way, [from, turn, size] = (["position", "rotation", "scale"] as const).map(name => numbersOf(places, name));
  const position = new Float64Array(3 * length), rotation = turns && new Float64Array(turn), scale = sizes && new Float64Array(size);
  let t0 = NaN, t1 = NaN, t2 = NaN, s0 = 1, s1 = 1, s2 = 1, last = 0;
  for (let i = 0, at = 0; i < length; i++, at += 3) {
    const x = from[at], y = from[at + 1], z = from[at + 2];
    position[at] = p0 * x + q0 * y + r0 * z + k, position[at + 1] = p1 * x + q1 * y + r1 * z + l, position[at + 2] = p2 * x + q2 * y + r2 * z + m;
    if (!turns && !sizes || Number.isNaN(x)) continue;
    if (turn[at] !== t0 || turn[at + 1] !== t1 || turn[at + 2] !== t2) {
      spaces.axes(t0 = turn[at], t1 = turn[at + 1], t2 = turn[at + 2], ways);
      let a0 = (p0 * ways[0] + q0 * ways[1] + r0 * ways[2]) * u, a1 = (p1 * ways[0] + q1 * ways[1] + r1 * ways[2]) * u, a2 = (p2 * ways[0] + q2 * ways[1] + r2 * ways[2]) * u;
      let b0 = (p0 * ways[3] + q0 * ways[4] + r0 * ways[5]) * v, b1 = (p1 * ways[3] + q1 * ways[4] + r1 * ways[5]) * v, b2 = (p2 * ways[3] + q2 * ways[4] + r2 * ways[5]) * v;
      let c0 = (p0 * ways[6] + q0 * ways[7] + r0 * ways[8]) * w, c1 = (p1 * ways[6] + q1 * ways[7] + r1 * ways[8]) * w, c2 = (p2 * ways[6] + q2 * ways[7] + r2 * ways[8]) * w;
      const whole = sqrt(a0 * a0 + a1 * a1 + a2 * a2) + sqrt(b0 * b0 + b1 * b1 + b2 * b2) + sqrt(c0 * c0 + c1 * c1 + c2 * c2) || 1;
      a0 /= whole, a1 /= whole, a2 /= whole, b0 /= whole, b1 /= whole, b2 /= whole, c0 /= whole, c1 /= whole, c2 /= whole;
      if (!unit(0, a0, a1, a2) && !unit(0, b1 * c2 - b2 * c1, b2 * c0 - b0 * c2, b0 * c1 - b1 * c0)) unit(0, 1, 0, 0);
      const d0 = turned[0], d1 = turned[1], d2 = turned[2], along = b0 * d0 + b1 * d1 + b2 * d2;
      if (!unit(3, b0 - d0 * along, b1 - d1 * along, b2 - d2 * along) && !unit(3, c1 * d2 - c2 * d1, c2 * d0 - c0 * d2, c0 * d1 - c1 * d0) && !unit(3, -d0 * d1, 1 - d1 * d1, -d2 * d1)) unit(3, 0, 0, 1);
      const e0 = turned[3], e1 = turned[4], e2 = turned[5];
      turned[6] = d1 * e2 - d2 * e1, turned[7] = d2 * e0 - d0 * e2, turned[8] = d0 * e1 - d1 * e0;
      s0 = u * whole * (a0 * d0 + a1 * d1 + a2 * d2), s1 = v * whole * (b0 * e0 + b1 * e1 + b2 * e2), s2 = w * whole * (c0 * turned[6] + c1 * turned[7] + c2 * turned[8]);
      if (rotation) anglesOf(turned, rotation, last = at);
    } else if (rotation) rotation[at] = rotation[last], rotation[at + 1] = rotation[last + 1], rotation[at + 2] = rotation[last + 2];
    if (scale) scale[at] *= s0, scale[at + 1] *= s1, scale[at + 2] *= s2;
  }
  return { position, ...rotation && { rotation }, ...scale && { scale } };
}

export function carried(places: Settled, by: Transform) {
  atMost(places.length, most, "places");
  usable(places);
  const { length } = places, columns = [columnOf(places, "position"), columnOf(places, "rotation"), columnOf(places, "scale")], carry = carryOf(by, !has(places, "rotation"));
  if (!length) return places;
  const onCard = !seatsOf(places) && (length >= crowd || columns.some(isColumn)) && fits(length, ...[...columns, ...columns].map(({ length }) => length));
  return usable(changed(places, onCard && carriedOnCard(places, by, carry) || carriedHere(places, carry)));
}
