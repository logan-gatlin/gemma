import type { Numbers, Vector2 } from "@gemma/core";
import { atMost, keysOf, memo, rangeOf } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { drawn as past, floats, goOn, isColumn, ranged, suits, type Column } from "@gemma/graphics/pass.ts";
import { fading, told, type Held } from "./dots.ts";
import { columnOf } from "./internal.ts";
import { boxIn, loosened, sizeIn, spanned } from "./laid.ts";
import { boxings, spread } from "./moved.ts";
import { angles, axes, group, run, settings, steps, threeOf } from "./on-card.ts";
import { acting, changed, eachName, most, moved, reach, seatsOf, usable, type Colored, type Name, type Settled } from "./places.ts";

const { abs, hypot, max, min } = Math, own = threeOf("own", "3u * i");
const all = (made: string) => `  let made = ${made};
  for (var k = 0u; k < 3u; k++) { out[3u * i + k] = made[k]; }`;
const posing = (body: string, table?: string, also?: string) => steps(["x", "y", "z"], ["own", "strength", ...table ? [table] : []], ["out"], `  let share = strength[min(i, arrayLength(&strength) - 1u)];
  let by = vec3f(settings.x, settings.y, settings.z);
${body}`, also);
const posings: Readonly<Record<Name, string>> = {
  position: posing(all(`${own} + axes(or(${threeOf("turns", "3u * i")}, vec3f(0))) * (by * share)`), "turns", axes),
  rotation: posing(all(`turned(or(${own}, vec3f(0)), by * share, share)`), "", `${axes}
${angles}
fn turned(was: vec3f, more: vec3f, share: f32) -> vec3f {
  if (share == 0) { return was; }
  if (all(was == vec3f(0))) { return more; }
  return angles(axes(was) * axes(more));
}`),
  scale: posing(`  let size = 1 + (by - 1) * share;
${all(`${own} * select(max(size, vec3f(0)), size, by < vec3f(0))`)}`),
  color: posing(`  let c = 4u * min(i, arrayLength(&tints) / 4u - 1u);
  let over = tints[c + 3u] * saturate(share);
  let all = over + own[4u * i + 3u] * (1 - over);
  let made = mix(${threeOf("own", "4u * i")}, ${threeOf("tints", "c")}, select(0.0, over / all, all > 0));
  for (var k = 0u; k < 3u; k++) { out[4u * i + k] = made[k]; }
  out[4u * i + 3u] = all;`, "tints"),
  opacity: posing("  out[i] = own[i] * saturate(1 + (by.x - 1) * share);"),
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

export type Strength = number | readonly (number | null)[] | Column;
type Shares = number | Float64Array | Column;
const isLevel = memo((rotation: Held) => !isColumn(rotation) && rotation.every(n => n === 0));
const product = ([a, b]: Vector2, [c, d]: Vector2) => rangeOf([a * c, a * d, b * c, b * d]);
export const sharesOf = (strength: Strength): Shares => typeof strength === "number" || isColumn(strength) ? strength : Float64Array.from(strength, n => n ?? 0);

function posedOnCard(places: Settled, { position: move, rotation, scale, color, colors = [color], opacity }: Colored, active: Record<Name, boolean>, strength: Shares) {
  const { length } = places, columns = eachName((name): Held => columnOf(places, name)), table = floats(typeof strength === "number" ? Float64Array.of(strength) : strength), made: Partial<Record<Name, Column>> = {};
  const shares = spread(strength), strongest = max(...shares.map(abs)), far = hypot(...move) * strongest, size = sizeIn(columns.scale, length), box = boxIn(places);
  const { longest, ...grown } = spanned(scale.map((goal): Vector2 => rangeOf(shares.map(share => goal < 0 ? 1 + (goal - 1) * share : max(0, 1 + (goal - 1) * share)))));
  if (strongest >= reach.scale || size.longest * longest >= reach.scale || max(...box.flat().map(abs)) + far >= reach.position) return null;
  const change = (name: Name, numbers: Numbers, ...more: readonly Held[]) =>
    run(posings[name], length, numbers, [floats(columns[name]), table, ...more.map(floats)], { out: columns[name].length }).out;
  if (active.position || !isColumn(columns.position)) {
    const level = isLevel(columns.rotation);
    made.position = told(change("position", move, columns.rotation), {
      loose: loosened(columns.position),
      box: three((k): Vector2 => {
        const [low, high] = level ? rangeOf(shares.map(share => move[k] * share)) : [-far, far];
        return [box[k][0] + low, box[k][1] + high];
      }),
    });
  }
  if (active.rotation) made.rotation = told(change("rotation", rotation), { loose: 1 });
  if (active.scale) made.scale = told(change("scale", scale), {
    loose: loosened(columns.scale), least: size.least * grown.least, widest: size.widest * grown.widest, spans: three(k => product(size.spans[k], grown.spans[k])),
  });
  if (active.color) made.color = ranged(change("color", [0, 0, 0], Float64Array.from(colors.flat())));
  if (active.opacity) made.opacity = told(change("opacity", [opacity, 0, 0]), { faint: true, clear: fading(columns.opacity).clear });
  return changed(places, made);
}

export function posed(places: Settled, by: Colored, strength: Strength) {
  atMost(places.length, most, "places");
  usable(places);
  const { length } = places, active = acting(by), shares = sharesOf(strength), touched = { ...active, position: true, rotation: active.rotation || active.position };
  const columns = keysOf(active).filter(name => touched[name]).map((name): Held => columnOf(places, name));
  const onCard = !seatsOf(places) && suits(length, typeof shares === "number" ? columns : [...columns, shares], ...columns.map(({ length }) => length));
  return onCard && posedOnCard(places, by, active, shares) || moved(places, by, typeof shares === "number" ? new Float64Array(length).fill(shares) : isColumn(shares) ? shares.read() : shares);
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
