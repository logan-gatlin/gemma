import { clamp, gp } from "@gemma/core";

const { abs, hypot, max } = Math;

const carriesAlpha = shape => (shape.tuple ?? shape).length === 4 || !!shape.union?.some(carriesAlpha);
export const seeThrough = ({ shapes, names, connected }) => shapes.color.some((shape, i) => connected.includes(names.color[i]) && carriesAlpha(shape));

export const rgba = ([r, g, b, a = 1]) => [r, g, b, clamp(a)];

export const tint = i => [[1, 0.62, 0.42], [0.42, 1, 0.62], [0.62, 0.42, 1]][i % 3];
export const fresh = i => i > 1 ? tint(i) : [i, i, i];

export function places(stops, names, { ends = false } = {}) {
  const last = names.length - 1;
  let reached = 0;
  return names.map((name, i) => reached = i && i < last || ends ? max(reached, stops[name] ?? i / last) : i ? 1 : 0);
}

export function stopsRule(stops) {
  if (!stops || !Object.values(stops).every(n => n >= 0 && n <= 1)) throw "Every stop lies between 0 and 1";
}

export function ramp(values, names, stops, options) {
  const colors = values.filter(color => color !== null), used = names.filter((_, i) => values[i] !== null);
  return used.length > 1 ? { used, colors: colors.map(rgba), stops: places(stops, used, options) } : null;
}

export const inked = colors => colors.map(([r, g, b, a]) => [r * a, g * a, b * a, a]);
export const ink = "fn ink(c: vec4f) -> vec4f { return c.a * vec4f(linearRGB(c.rgb / max(c.a, 1e-5)), 1); }\n";
export const ramped = count => ink + `fn ramp(t: f32, soft: f32) -> vec4f {
  var color = colors[0];
  for (var i = 1; i < ${count}; i++) {
    let ends = vec2f(stops[i - 1], stops[i]);
    let gap = max(ends.y - ends.x, soft);
    color = mix(color, colors[i], select(step(ends.y, t), saturate((t - 0.5 * (ends.x + ends.y - gap)) / gap), gap > 0.0));
  }
  return color;
}
`;

export function colorAt(stops, at) {
  const next = stops.findIndex(stop => stop[0] > at);
  if (next === 0) return stops[0].slice(1);
  if (next < 0) return stops.at(-1)?.slice(1) ?? [0, 0, 0, 0];
  const a = stops[next - 1], b = stops[next], t = (at - a[0]) / (b[0] - a[0]);
  const alpha = a[4] + (b[4] - a[4]) * t;
  if (!alpha) return [0, 0, 0, 0];
  return [...[1, 2, 3].map(i => (a[i] * a[4] * (1 - t) + b[i] * b[4] * t) / alpha), alpha];
}

export const finer = stops => stops.flatMap((stop, i) => {
  const next = stops[i + 1], fades = next && stop[4] !== next[4] && [1, 2, 3].some(c => stop[c] !== next[c]);
  const n = fades && next[0] > stop[0] ? 12 : 1;
  return Array.from({ length: n }, (_, k) => {
    const at = stop[0] + k / n * (n > 1 ? next[0] - stop[0] : 0);
    return [at, ...(k ? colorAt(stops, at) : fades && !stop[4] ? [...next.slice(1, 4), 0] : stop.slice(1))];
  });
});

export function grabbed(spots, stops, held, forward, aside) {
  const [x, y] = spots[held], stack = spots.flatMap((spot, i) => hypot(spot[0] - x, spot[1] - y) < 0.5 ? i : []);
  const last = spots.length - 1, end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  if (end !== undefined && !(abs(forward) > abs(aside))) return end;
  return (forward < 0 ? inner.find(i => stops[i] > 0) : inner.findLast(i => stops[i] < 1)) ?? end;
}

export function drop(p, at, [r, g, b], radius, locked) {
  p.bead(...at, radius, locked);
  p.draw.circle(...at, radius - 2.5, { fill: gp.hex([r, g, b]), stroke: "#ffffffb0", strokeWidth: 0.7 });
}
