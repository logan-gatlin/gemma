import { gp, type Vector2 } from "@gemma/core";
import { canvas, travel } from "@gemma/ui";
import { scaleOf } from "./follow.ts";

const width = 212, height = 112, edge = 14, now = width - 16, most = 60;
type Spot = readonly [number | null, number];

function placeOf(value: unknown): Spot | null {
  if (typeof value === "number" || typeof value === "boolean") return [null, Number(value)];
  const { position, origin } = Object(value), [x, y] = [position ?? origin ?? value].flat();
  return Number.isFinite(x) && Number.isFinite(y) ? [x, y] : null;
}

export function track(trail: readonly unknown[] | null, listed: boolean) {
  const last = (trail?.length ?? 0) - 1;
  const lists = listed && trail ? trail.map(list => Array.isArray(list) ? list : []) : null;
  const lanes = lists ? Array.from({ length: Math.min(most, Math.max(...lists.map(list => list.length))) }, (_, k) => lists.map(list => placeOf(list[k])))
    : trail ? [trail.map(placeOf)] : [];
  const places = lanes.flat().filter(place => place !== null), along = (i: number) => last ? edge + (now - edge) * i / last : now;
  const spread = (axis: 0 | 1) => {
    const values = places.map(place => place[axis] ?? 0);
    return [Math.min(...values), Math.max(...values)] as const;
  };
  const level = (_: unknown, i: number): Vector2 => [along(i), height / 2];
  let at: (place: Spot, i: number) => Vector2 = level;
  if (places.length && places[0][0] !== null) {
    const [across, up] = [spread(0), spread(1)], ratio = (width - 2 * edge) / (height - 2 * edge);
    const [low, high] = scaleOf(0, Math.max((across[1] - across[0]) / ratio, up[1] - up[0]));
    const size = travel("size", high - low), middle = [across, up].map(([a, b], i) => travel("middle" + i, Math.round((a + b) / size) * size / 2));
    const unit = (height - 2 * edge) / size / 1.5;
    at = ([x, y]) => [width / 2 + ((x ?? 0) - middle[0]) * unit, height / 2 - (y - middle[1]) * unit];
  } else if (places.length) {
    const [low, high] = scaleOf(...spread(1)).map((n, i) => travel("end" + i, n));
    at = ([, n], i) => [along(i), height - edge - (n - low) / (high - low) * (height - 2 * edge)];
  }
  const inside = ([x, y]: Vector2): Vector2 => [Math.max(8, Math.min(width - 8, x)), Math.max(8, Math.min(height - 8, y))];
  const rows = places.length ? lanes.map(lane => lane.map((place, i) => place && inside(at(place, i)))) : trail ? [trail.map(level)] : [];
  const many = rows.length > 1, dotted = !many && last < 60;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    for (let i = 0; i <= 8; i++) {
      const x = edge + (now - edge) * i / 8, y = edge + (height - 2 * edge) * i / 4;
      p.path([[x, edge], [x, height - edge]], { stroke: "#294044" });
      if (i <= 4) p.path([[edge, y], [now, y]], { stroke: "#294044" });
    }
    if (!trail) return void p.show(null, 0, 0, width, height);
    if (places.length && last) {
      const line = rows.flatMap(row => row.map((point, i) => point && (row[i - 1] ? "L" : "M") + gp.point(point))).filter(Boolean).join("");
      p.path(line, { stroke: "cable", opacity: 0.35, width: 1.4 });
    }
    if (typeof trail[last] === "string") p.show(trail[last], edge, 16, now - edge, 22, { color: "cable", align: "end" });
    for (const row of rows) row.forEach((point, i) => {
      if (!point || !dotted && i < last) return;
      const age = last ? i / last : 1;
      p.circle(...point, (many ? 0.6 : 1) * (1.4 + 3 * age), { fill: "cable", opacity: 0.275 + 0.725 * age });
    });
  });
}
