import type { Numbers, Vector2, Vector3 } from "@gemma/core";
import { atMost, memo } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { drawn as past, fits, floats, goOn, isColumn, ranged, type Column } from "@gemma/graphics/pass.ts";
import { fading, told, type Held } from "./dots.ts";
import { columnOf } from "./internal.ts";
import { boxIn, loosened, sizeIn } from "./laid.ts";
import { boxings } from "./moved.ts";
import { angles, axes, group, run, settings, steps, threeOf } from "./on-card.ts";
import { acting, changed, eachName, most, reach, seatsOf, usable, type Change, type Name, type Settled } from "./places.ts";

const { abs, hypot, max, min, sqrt } = Math, own = threeOf("own", "3u * i");
const all = (made: string) => `  let made = ${made};
  for (var k = 0u; k < 3u; k++) { out[3u * i + k] = made[k]; }`;
const posings: Readonly<Record<Name, string>> = {
  position: steps(["x", "y", "z"], ["own", "strength", "turns"], ["out"],
    all(`${own} + axes(or(${threeOf("turns", "3u * i")}, vec3f(0))) * (vec3f(settings.x, settings.y, settings.z) * strength[i])`), axes),
  rotation: steps(["x", "y", "z"], ["own", "strength"], ["out"], all(`turned(or(${own}, vec3f(0)), vec3f(settings.x, settings.y, settings.z) * strength[i], strength[i])`), `${axes}
${angles}
fn turned(was: vec3f, more: vec3f, share: f32) -> vec3f {
  if (share == 0) { return was; }
  if (all(was == vec3f(0))) { return more; }
  return angles(axes(was) * axes(more));
}`),
  scale: steps(["x", "y", "z"], ["own", "strength"], ["out"], `  let goal = vec3f(settings.x, settings.y, settings.z);
  let size = 1 + (goal - 1) * strength[i];
${all(`${own} * select(max(size, vec3f(0)), size, goal < vec3f(0))`)}`),
  color: steps(["r", "g", "b", "a", "x", "y", "z"], ["own", "strength"], ["out"], `  let over = settings.a * saturate(strength[i]);
  let all = over + own[4u * i + 3u] * (1 - over);
  let made = mix(${threeOf("own", "4u * i")}, vec3f(settings.r, settings.g, settings.b), select(0.0, over / all, all > 0));
  for (var k = 0u; k < 3u; k++) { out[4u * i + k] = made[k]; }
  out[4u * i + 3u] = all;`),
  opacity: steps(["share", "y", "z"], ["own", "strength"], ["out"], "  out[i] = own[i] * saturate(1 + (settings.share - 1) * strength[i]);"),
};
const picking = `${settings(["count", "all", "rows", "wide"])}
@group(0) @binding(1) var<storage, read> strength: array<f32>;
@group(0) @binding(2) var<storage, read_write> out: array<f32>;
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let wide = u32(settings.wide);
  if (id.x < u32(settings.count)) { out[id.x] = strength[id.x / wide * u32(settings.all) / u32(settings.rows) * wide + id.x % wide]; }
}`;

foresee(() => [...Object.values(posings), picking, ...boxings]);

const isLevel = memo((rotation: Held) => !isColumn(rotation) && rotation.every(n => n === 0));
const product = ([a, b]: Vector2, [c, d]: Vector2): Vector2 => {
  const ends = [a * c, a * d, b * c, b * d];
  return [min(...ends), max(...ends)];
};

export const isShare = (data: unknown): data is Column => isColumn(data) && !!data.range && data.range[0] >= 0 && data.range[1] <= 1;
export function posedOnCard(places: Settled, by: Change, strength: Column) {
  atMost(places.length, most, "places");
  usable(places);
  const { length } = places, columns = eachName((name): Held => columnOf(places, name)), sizes = Object.values(columns).map(({ length }) => length);
  if (!length || seatsOf(places) || !fits(length, ...sizes, ...sizes)) return null;
  const { position: move, rotation, scale, color, opacity } = by, active = acting(by), far = hypot(...move), made: Partial<Record<Name, Column>> = {};
  const size = sizeIn(columns.scale, length), box = boxIn(places);
  if (size.longest * max(...scale.map(abs)) >= reach.scale || max(...box.flat().map(abs)) + far >= reach.position) return null;
  const change = (name: Name, numbers: Numbers, ...more: readonly Held[]) =>
    run(posings[name], length, numbers, [floats(columns[name]), strength, ...more.map(floats)], { out: columns[name].length }).out;
  if (active.position || !isColumn(columns.position)) {
    const level = isLevel(columns.rotation);
    made.position = told(change("position", move, columns.rotation), {
      loose: loosened(columns.position),
      box: three((k): Vector2 => [box[k][0] + (level ? min(0, move[k]) : -far), box[k][1] + (level ? max(0, move[k]) : far)]),
    });
  }
  if (active.rotation) made.rotation = told(change("rotation", rotation), { loose: 1 });
  if (active.scale) {
    const least = ([x, y]: Vector3) => sqrt(max(0, min(1, x)) * max(0, min(1, y))), widest = ([x, y]: Vector3) => sqrt(max(1, abs(x)) * max(1, abs(y)));
    made.scale = told(change("scale", scale), {
      loose: loosened(columns.scale), least: size.least * least(scale), widest: size.widest * widest(scale), spans: three(k => product(size.spans[k], [min(1, scale[k]), max(1, scale[k])])),
    });
  }
  if (active.color) made.color = ranged(change("color", [...color, 0, 0, 0]));
  if (active.opacity) made.opacity = told(change("opacity", [opacity, 0, 0]), { faint: true, clear: fading(columns.opacity).clear });
  return changed(places, made);
}

interface Asked { readonly from: Column; readonly out: Column }
const looks = past as { last?: { readonly asked: Asked; readonly told: Numbers } };
export function picked(strength: Column, most: number, wide = 1): Numbers {
  const all = strength.length / wide, rows = min(all, most), ask = (): Asked => ({ from: strength, out: run(picking, rows * wide, [all, rows, wide], [strength], { out: rows * wide }).out });
  let { asked = ask(), told = [] } = looks.last ?? {};
  looks.last = undefined;
  if (asked.out.isRead) {
    told = Array.from(asked.out.read());
    if (asked.from !== strength) asked = ask();
  }
  if (asked.from !== strength || !asked.out.isRead) {
    if (goOn(true)) asked.out.order();
    else told = Array.from((asked = asked.from === strength ? asked : ask()).out.read());
  }
  looks.last = { asked, told };
  return told;
}
