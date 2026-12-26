import { clamp, gp, type Color, type Kind, type Numbers, type Tools, type Vector2, type Vector3, type Vector4 } from "@gemma/core";

export type Stop = readonly [at: number, r: number, g: number, b: number, a: number];
type Held = Readonly<Record<string, number>>;
const { abs, hypot, max } = Math;

const carriesAlpha = (shape: Kind): boolean => (shape.tuple ?? shape).length === 4 || !!shape.union?.some(carriesAlpha);
interface Colored { readonly shapes: { readonly color: readonly Kind[] }; readonly names: { readonly color: readonly string[] }; readonly connected: readonly string[] }
export const seeThrough = ({ shapes, names, connected }: Colored) => shapes.color.some((shape, i) => connected.includes(names.color[i]) && carriesAlpha(shape));

export const rgba = ([r, g, b, a = 1]: Color): Vector4 => [r, g, b, clamp(a)];

const tints: readonly Vector3[] = [[1, 0.62, 0.42], [0.42, 1, 0.62], [0.62, 0.42, 1]];
export const tint = (i: number) => tints[i % 3];
export const fresh = (i: number): Vector3 => i > 1 ? tint(i) : [i, i, i];

export function places(stops: Held, names: readonly string[], { ends = false }: { readonly ends?: boolean } = {}) {
  const last = names.length - 1;
  let reached = 0;
  return names.map((name, i) => reached = i && i < last || ends ? max(reached, stops[name] ?? i / last) : i ? 1 : 0);
}

export function stopsRule(stops: Held) {
  if (!stops || !Object.values(stops).every(n => n >= 0 && n <= 1)) throw "Every stop lies between 0 and 1";
}

export function ramp(values: readonly (Color | null)[], names: readonly string[], stops: Held, options?: { readonly ends?: boolean }) {
  const colors = values.filter(color => color !== null), used = names.filter((_, i) => values[i] !== null);
  return used.length > 1 ? { used, colors: colors.map(rgba), stops: places(stops, used, options) } : null;
}

export const inked = (colors: readonly Vector4[], stops: Numbers) => ({ colors: colors.map(([r, g, b, a]) => [r * a, g * a, b * a]), stops: colors.map((color, i) => [stops[i], color[3]]) });
export const ink = `input colors: array<vec3f>;
input stops: array<vec2f>;
fn colorOf(i: i32) -> vec4f { return vec4f(colors[i], stops[i].y); }
fn ink(c: vec4f) -> vec4f { return c.a * vec4f(linearRGB(c.rgb / max(c.a, 1e-5)), 1); }
`;
export const ramped = (count: number) => ink + `fn ramp(t: f32, soft: f32) -> vec4f {
  var color = colorOf(0);
  for (var i = 1; i < ${count}; i++) {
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

export function grabbed(spots: readonly Vector2[], stops: Numbers, held: number, forward: number, aside: number) {
  const [x, y] = spots[held], stack = spots.flatMap((spot, i) => hypot(spot[0] - x, spot[1] - y) < 0.5 ? i : []);
  const last = spots.length - 1, end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  if (end !== undefined && !(abs(forward) > abs(aside))) return end;
  return (forward < 0 ? inner.find(i => stops[i] > 0) : inner.findLast(i => stops[i] < 1)) ?? end;
}

export function drop(p: Tools, at: Vector2, [r, g, b]: Color, radius: number, locked = false) {
  p.bead(...at, radius, locked);
  p.draw.circle(...at, radius - 2.5, { fill: gp.hex([r, g, b]), stroke: "#ffffffb0", strokeWidth: 0.7 });
}
