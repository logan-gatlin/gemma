import { clamp, gp, numbered } from "@gemma/core";

const { abs, hypot, max } = Math;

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

export function grabbed(spots, stops, held, forward, aside) {
  const [x, y] = spots[held], stack = spots.flatMap((spot, i) => hypot(spot[0] - x, spot[1] - y) < 0.5 ? i : []);
  const last = spots.length - 1, end = [last, 0].find(i => stack.includes(i)), inner = stack.filter(i => i > 0 && i < last);
  if (end !== undefined && !(abs(forward) > abs(aside))) return end;
  return (forward < 0 ? inner.find(i => stops[i] > 0) : inner.findLast(i => stops[i] < 1)) ?? end;
}

export function drop(p, at, [r, g, b], radius, locked) {
  p.bead(at, radius, locked);
  p.draw.circle(...at, radius - 2.5, { fill: gp.hex([r, g, b]), stroke: "#ffffffb0", strokeWidth: 0.7 });
}
