import { any, array, color, input, number, optional, setting, type Color, type Kind, type Numbers, type Vector2, type Vector4 } from "@gemma/core";
import { clamp, mustMatch } from "@gemma/core/internal.ts";
import type { Pen } from "@gemma/ui";

export type Stop = readonly [at: number, r: number, g: number, b: number, a: number];
type Held = Readonly<Record<string, number>>;
const { abs, hypot, max } = Math;

type Colors = readonly (Color | null | undefined)[];

export const rgba = (color: Color): Color => color[3] < 0 || color[3] > 1 ? [color[0], color[1], color[2], clamp(color[3])] : color;
export const opaque = ([r, g, b]: Color): Color => [r, g, b, 1];

const tints: readonly Color[] = [[1, 0.62, 0.42, 1], [0.42, 1, 0.62, 1], [0.62, 0.42, 1, 1]];
export const tint = (i: number) => tints[i % 3];
export const fresh = (i: number): Color => i > 1 ? tint(i) : [i, i, i, 1];

export function places(stops: Held, names: readonly string[], { ends = false }: { readonly ends?: boolean } = {}) {
  const last = names.length - 1;
  let reached = 0;
  return names.map((name, i) => reached = i && i < last || ends ? max(reached, stops[name] ?? i / last) : i ? 1 : 0);
}

export const handlesSetting = setting(any() as Kind<Held>, {}, "", { check(handles) { if (!handles || !Object.values(handles).every(n => n >= 0 && n <= 1)) throw "Every handle lies between 0 and 1"; } });
export const stopsPort = input(optional(array(number())), null, "Where each color lies from 0 to 1, instead of the handles.");

export type Listed = readonly (number | null)[] | null | undefined;
export function ramp(values: Colors, names: readonly string[], handles: Held, listed: Listed, { ends, title }: { readonly ends?: boolean; readonly title?: string } = {}) {
  if (listed === null) return null;
  if (listed && title) mustMatch(["Stops", title], listed, values);
  const known = names.flatMap((name, i) => {
    const color = values[i], at = listed ? listed[i] : 0;
    return color && at != null ? { name, at, color: rgba(color) } : [];
  });
  if (known.length < 2) return null;
  let reached = 0;
  const used = known.map(({ name }) => name);
  return { used, colors: known.map(({ color }) => color), stops: listed ? known.map(({ at }) => reached = max(reached, clamp(at))) : places(handles, used, { ends }) };
}

export const inked = (colors: readonly Vector4[], stops: Numbers) => ({ colors: colors.map(([r, g, b, a]) => [r * a, g * a, b * a]), stops: colors.map((color, i) => [stops[i], color[3]]) });
export const ink = `input colors: array<vec3f>;
input stops: array<vec2f>;
fn colorOf(i: i32) -> vec4f { return vec4f(colors[i], stops[i].y); }
fn ink(c: vec4f) -> vec4f { return c.a * vec4f(linearRGB(c.rgb / max(c.a, 1e-5)), 1); }
`;
export const ramped = ink + `fn ramp(t: f32, soft: f32) -> vec4f {
  var color = colorOf(0);
  for (var i = 1; i < colorsCount; i++) {
    let ends = vec2f(stops[i - 1].x, stops[i].x);
    let gap = max(ends.y - ends.x, soft);
    color = mix(color, colorOf(i), select(step(ends.y, t), saturate((t - 0.5 * (ends.x + ends.y - gap)) / gap), gap > 0.0));
  }
  return color;
}
`;

const bare = ([, ...color]: Stop): Vector4 => color;
export function colorAt(stops: readonly Stop[], at: number): Vector4 {
  const next = stops.findIndex(stop => stop[0] > at);
  if (next === 0) return bare(stops[0]);
  if (next < 0) return stops.length ? bare(stops[stops.length - 1]) : [0, 0, 0, 0];
  const a = stops[next - 1], b = stops[next], t = (at - a[0]) / (b[0] - a[0]);
  const alpha = a[4] + (b[4] - a[4]) * t;
  if (!alpha) return [0, 0, 0, 0];
  const mixed = (i: 1 | 2 | 3) => (a[i] * a[4] * (1 - t) + b[i] * b[4] * t) / alpha;
  return [mixed(1), mixed(2), mixed(3), alpha];
}

export const finer = (stops: readonly Stop[]): Stop[] => stops.flatMap((stop, i) => {
  const next = stops[i + 1], fades = next && stop[4] !== next[4] && [1, 2, 3].some(c => stop[c] !== next[c]);
  const n = fades && next[0] > stop[0] ? 12 : 1;
  return Array.from({ length: n }, (_, k): Stop => {
    const at = stop[0] + k / n * (n > 1 ? next[0] - stop[0] : 0);
    return [at, ...(k ? colorAt(stops, at) : fades && !stop[4] ? [next[1], next[2], next[3], 0] as const : bare(stop))];
  });
});

export function band(p: Pen, { colors, stops }: NonNullable<ReturnType<typeof ramp>>, left: number, top: number, width: number, height: number) {
  p.show([0, 0, 0, 0], left - 1, top - 1, width + 2, height + 2, { type: color() });
  const steps = finer([[0, ...colors[0]], ...colors.map((color, i): Stop => [stops[i], ...color]), [1, ...colors[colors.length - 1]]]);
  steps.slice(1).forEach(([to, ...next], i) => {
    const [from, ...last] = steps[i];
    if (to > from) p.rect(left + width * from, top, width * (to - from), height, [last, next, 90]);
  });
}

export function grabbed(spots: readonly Vector2[], stops: Numbers, held: number, forward: number, aside: number) {
  const [x, y] = spots[held], stack = spots.flatMap((spot, i) => hypot(spot[0] - x, spot[1] - y) < 0.5 ? i : []);
  const last = spots.length - 1, end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  if (end !== undefined && !(abs(forward) > abs(aside))) return end;
  return (forward < 0 ? inner.find(i => stops[i] > 0) : inner.findLast(i => stops[i] < 1)) ?? end;
}
