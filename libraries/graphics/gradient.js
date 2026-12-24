import { gp } from "@gemma/core";

const { max, min } = Math;

export const rgba = ([r, g, b, a = 1]) => [r, g, b, a].map(n => max(0, min(1, n)));

export function places(stops, names, { ends = false } = {}) {
  const last = names.length - 1;
  let reached = 0;
  return names.map((name, i) => reached = i && i < last || ends ? max(reached, stops[name] ?? (last && i / last)) : i ? 1 : 0);
}

export function drop({ draw, cast }, [x, y], [r, g, b], radius) {
  draw.circle(x, y, radius, { fill: "#0f1416", shadow: cast(1.4) });
  draw.circle(x, y, radius - 0.9, { fill: gp.linear("#8b979c", "#262e31") });
  draw.circle(x, y, radius - 2.5, { fill: gp.hex([r, g, b]), stroke: "#ffffffb0", strokeWidth: 0.7 });
}
