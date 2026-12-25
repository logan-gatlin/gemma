import { clamp, gp, numbered } from "@gemma/core";

const { abs, hypot, max, min } = Math;

export const rgba = ([r, g, b, a = 1]) => [r, g, b, a].map(n => clamp(n));

export function places(stops, names, { ends = false } = {}) {
  const last = names.length - 1;
  let reached = 0;
  return names.map((name, i) => reached = i && i < last || ends ? max(reached, stops[name] ?? (last && i / last)) : i ? 1 : 0);
}

const plain = [[0, 0, 0, 1], [1, 1, 1, 1]];
export function ramp(values, connected, stops, options) {
  const names = numbered(values, "color").filter(name => values[name] !== null || connected.includes(name)), used = names.filter(name => values[name] !== null);
  if (names.length && !used.length) return null;
  return { used, colors: used.length ? used.map(name => rgba(values[name])) : plain, stops: places(stops, used.length ? used : ["", " "], options) };
}

export function grabbed(spots, stops, { x, y }, forward, aside) {
  const away = spots.map(spot => hypot(spot[0] - x, spot[1] - y)), near = min(...away);
  if (near >= 12) return;
  const top = spots[away.indexOf(near)], stack = spots.flatMap((spot, i) => hypot(spot[0] - top[0], spot[1] - top[1]) < 0.5 ? i : []);
  const last = spots.length - 1, end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  if (end !== undefined && !(abs(forward) > abs(aside))) return end;
  return (forward < 0 ? inner.find(i => stops[i] > 0) : inner.findLast(i => stops[i] < 1)) ?? end;
}

export function drop({ draw, cast }, [x, y], [r, g, b], radius) {
  draw.circle(x, y, radius, { fill: "#0f1416", shadow: cast(1.4) });
  draw.circle(x, y, radius - 0.9, { fill: gp.linear("#8b979c", "#262e31") });
  draw.circle(x, y, radius - 2.5, { fill: gp.hex([r, g, b]), stroke: "#ffffffb0", strokeWidth: 0.7 });
}
