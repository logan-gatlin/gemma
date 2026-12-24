import { instruments } from "@gemma/core";
import { scaleOf } from "./follow.js";

const width = 212, height = 112, edge = 14, now = width - 16, most = 60;
const round = n => Math.round(n * 100) / 100;

function placeOf(value) {
  if (typeof value === "number" || typeof value === "boolean") return [null, Number(value)];
  const [x, y] = [value?.position ?? value?.origin ?? value].flat();
  return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
}

export function track(trail, listed) {
  const { mint, dim, screen, travel } = instruments, last = (trail?.length ?? 0) - 1;
  const lanes = !trail ? [] : !listed ? [trail.map(placeOf)]
    : Array.from({ length: Math.min(most, Math.max(...trail.map(list => list.length))) }, (_, k) => trail.map(list => placeOf(list[k])));
  const places = lanes.flat().filter(Boolean), along = i => last ? edge + (now - edge) * i / last : now;
  const spread = axis => {
    const values = places.map(place => place[axis]);
    return [Math.min(...values), Math.max(...values)];
  };
  let at = (_, i) => [along(i), height / 2];
  if (places.length && places[0][0] !== null) {
    const [across, up] = [spread(0), spread(1)], ratio = (width - 2 * edge) / (height - 2 * edge);
    const [low, high] = scaleOf(0, Math.max((across[1] - across[0]) / ratio, up[1] - up[0]));
    const size = travel("size", high - low), middle = [across, up].map(([a, b], i) => travel("middle" + i, Math.round((a + b) / size) * size / 2));
    const unit = (height - 2 * edge) / size / 1.5;
    at = ([x, y]) => [width / 2 + (x - middle[0]) * unit, height / 2 - (y - middle[1]) * unit];
  } else if (places.length) {
    const [low, high] = scaleOf(...spread(1)).map((n, i) => travel("end" + i, n));
    at = ([, n], i) => [along(i), height - edge - (n - low) / (high - low) * (height - 2 * edge)];
  }
  const inside = ([x, y]) => [round(Math.max(8, Math.min(width - 8, x))), round(Math.max(8, Math.min(height - 8, y)))];
  const rows = places.length ? lanes.map(lane => lane.map((place, i) => place && inside(at(place, i)))) : trail ? [trail.map((_, i) => at(null, i))] : [];
  const many = rows.length > 1, dotted = !many && last < 60;
  return screen(height, p => {
    p.graticule(edge, edge, now, height - edge, 8, 4);
    if (!trail) return p.line(width / 2 - 7, height / 2, width / 2 + 7, height / 2, dim, 2.4);
    if (places.length && last) p.path(rows.flatMap(row => row.map((point, i) => point && (row[i - 1] ? "L" : "M") + point)).filter(Boolean).join(""), mint + "50", 1.4);
    for (const row of rows) row.forEach((point, i) => {
      if (!point || !dotted && i < last) return;
      const age = last ? i / last : 1;
      p.draw.circle(...point, (many ? 0.6 : 1) * (1.4 + 3 * age), { fill: mint + Math.round(70 + 185 * age).toString(16) });
    });
  }, width);
}
