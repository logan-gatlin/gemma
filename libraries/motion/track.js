import { instruments } from "@gemma/core";
import { scaleOf } from "./follow.js";

const width = 212, height = 112, edge = 14, now = width - 16;
const round = n => Math.round(n * 100) / 100;

function placeOf(value) {
  if (typeof value === "number" || typeof value === "boolean") return [null, Number(value)];
  const [x, y] = value?.origin ?? (Array.isArray(value) ? value : []);
  return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
}

export function track(trail) {
  const { mint, dim, screen, travel } = instruments;
  const places = trail?.map(placeOf) ?? [], last = places.length - 1;
  const shown = places.length > 0 && places.every(place => place !== null), flat = shown && places[0][0] !== null;
  const spread = axis => {
    const values = places.map(place => place[axis]);
    return [Math.min(...values), Math.max(...values)];
  };
  let points = places.map((_, i) => [last ? edge + (now - edge) * i / last : now, height / 2]);
  if (flat) {
    const [across, up] = [spread(0), spread(1)], ratio = (width - 2 * edge) / (height - 2 * edge);
    const [low, high] = scaleOf(0, Math.max((across[1] - across[0]) / ratio, up[1] - up[0]));
    const size = travel("size", high - low), middle = [across, up].map(([a, b], i) => travel("middle" + i, Math.round((a + b) / size) * size / 2));
    const unit = (height - 2 * edge) / size / 1.5;
    points = places.map(([x, y]) => [width / 2 + (x - middle[0]) * unit, height / 2 - (y - middle[1]) * unit]);
  } else if (shown) {
    const [low, high] = scaleOf(...spread(1)).map((n, i) => travel("end" + i, n));
    points = points.map(([x], i) => [x, height - edge - (places[i][1] - low) / (high - low) * (height - 2 * edge)]);
  }
  points = points.map(([x, y]) => [round(Math.max(8, Math.min(width - 8, x))), round(Math.max(8, Math.min(height - 8, y)))]);
  return screen(height, p => {
    p.graticule(edge, edge, now, height - edge, 8, 4);
    if (last < 0) return p.line(width / 2 - 7, height / 2, width / 2 + 7, height / 2, dim, 2.4);
    if (shown && last) p.path("M" + points.join("L"), mint + "50", 1.4);
    if (last < 60) points.forEach(([x, y], i) => {
      const age = last ? i / last : 1;
      p.draw.circle(x, y, 1.4 + 3 * age, { fill: mint + Math.round(70 + 185 * age).toString(16) });
    });
    else p.draw.circle(...points[last], 4.4, { fill: mint });
  }, width);
}
