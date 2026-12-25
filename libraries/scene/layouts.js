import { atMost, createPoints, number, string, struct, transforms, vector } from "@gemma/core";
import { layersOf, together } from "@gemma/graphics";
import { ruler } from "@gemma/graphics/knots.js";
import { scatter, solidsOf } from "./scatter.js";
import { fitting } from "./trace.js";

const { abs, atan2, floor, max, PI } = Math;
export const limit = 1_000_000;
const faraway = "The numbers are too large";

export const element = struct({
  id: string(), order: number(), index: number(), position: vector(3), rotation: vector(3),
}, "place");

export const layouts = ["Line", "Ring", "Grid", "Path", "Scatter"];

const whole = n => max(0, floor(n));
export const total = (kind, { count, rows, items }) => items ? items.length : kind === "Grid" ? whole(count) * whole(rows) : whole(count);

export function sized(kind, { count, rows, items }) {
  if (!items) return { count, rows };
  return kind === "Grid" ? { count, rows: Math.ceil(items.length / max(1, whole(count))) } : { count: items.length, rows };
}

const planes = { Wall: ([x, y]) => [x, y, 0], Floor: ([x, y]) => [x, 0, -y] };
export const planeNames = Object.keys(planes);
export const originOf = (position, plane) => position.length === 2 ? planes[plane](position) : position;

export const lineOf = guide => guide.layers ? together(layersOf(guide).map(({ path }) => path)) : guide;

const middle = count => (count - 1) / 2, way = new Float64Array(9);

const stands = {
  Line({ length, spacing, rotation }) {
    const step = spacing[0] ?? spacing, [x, y] = transforms.axes(0, 0, rotation, way);
    return { length, id: String, stand(i, spot) {
      const along = (i - middle(length)) * step;
      spot.x = x * along, spot.y = y * along, spot.lean = rotation;
    } };
  },
  Ring({ length, radius, rotation, plane }) {
    const outward = plane === "Floor" ? 90 : -90;
    return { length, id: String, stand(i, spot) {
      const around = rotation + 360 * i / length;
      transforms.axes(0, 0, around, way);
      spot.x = way[0] * radius, spot.y = way[1] * radius, spot.lean = around + outward;
    } };
  },
  Grid({ length, count, spacing, rotation }) {
    const columns = max(1, whole(count)), lines = Math.ceil(length / columns), [across, down] = [spacing[0] ?? spacing, spacing[1] ?? spacing];
    const [a, b, , c, d] = transforms.axes(0, 0, rotation, way);
    return { length, id: i => i % columns + "," + floor(i / columns), stand(i, spot) {
      const column = i % columns, u = (column - middle(columns)) * across, v = (middle(lines) - (i - column) / columns) * down;
      spot.x = a * u + c * v, spot.y = b * u + d * v, spot.lean = rotation;
    } };
  },
  Path({ guide, length: count }) {
    const rulers = fitting(lineOf(guide)).contours.map(contour => ({ ...ruler(contour), open: contour.closed ? 0 : 1 }));
    const shares = share(rulers, count);
    const spots = rulers.flatMap(({ length, at, open }, line) => Array.from({ length: shares[line] }, (_, i) =>
      ({ id: line + "," + i, ...at(length * i / max(1, shares[line] - open)) })));
    return { length: spots.length, id: i => spots[i].id, stand(i, spot) {
      const { position, tangent } = spots[i];
      spot.x = position[0], spot.y = position[1], spot.lean = atan2(tangent[1], tangent[0]) * 180 / PI;
    } };
  },
};

const sum = numbers => numbers.reduce((all, n) => all + n, 0);
function share(rulers, count) {
  const long = sum(rulers.map(({ length }) => length)), sure = count - sum(rulers.map(({ open }) => open + 0.5));
  if (!long) return rulers.map(() => 0);
  const shares = rulers.map(({ length, open }) => {
    const n = sure > 0 ? floor(length / long * sure + 0.5) : 0;
    return n && n + open;
  });
  const step = ({ length, open }, n) => length / (max(0, n - open) + 0.5), steps = rulers.map((ruler, i) => step(ruler, shares[i]));
  for (let left = count - sum(shares); left; left--) {
    let next = 0;
    for (let i = 1; i < steps.length; i++) if (steps[i] > steps[next]) next = i;
    steps[next] = step(rulers[next], ++shares[next]);
  }
  return shares;
}

let last;
function numbered(length, id) {
  if (id === String && last?.length === length) return last.columns;
  const order = new Float64Array(length), index = new Float64Array(length);
  for (let i = 0; i < length; i++) order[i] = i, index[i] = i / max(1, length - 1);
  const { columns } = createPoints({ id: string(), order: number(), index: number() }, { id: Array.from({ length }, (_, i) => id(i)), order, index });
  if (id === String) last = { length, columns };
  return columns;
}

export function arrange({ layout, guide, ...settings }) {
  const { plane, turn, position } = settings, laid = plane === "Floor";
  if (Object.values(settings).includes(null) || ["Path", "Scatter"].includes(layout) && !guide) return null;
  if (layout === "Path" && solidsOf(guide)) throw "A mesh has no path";
  const wanted = total(layout, settings);
  atMost(wanted, limit, "places");
  if (layout === "Scatter") {
    const { length, ...columns } = scatter(guide, { count: wanted, seed: settings.seed, laid, follow: turn !== "Upright" });
    return createPoints(element.fields, { ...numbered(length, String), ...columns });
  }
  const [ox, oy, oz] = layout === "Path" ? [0, 0, 0] : originOf(position, plane);
  const { length, id, stand } = stands[layout]({ ...settings, guide, length: wanted });
  const columns = { ...numbered(length, id), position: new Float64Array(3 * length), rotation: new Float64Array(3 * length) };
  const { position: at, rotation } = columns, spot = { x: 0, y: 0, lean: 0 };
  for (let i = 0, k = 0; i < length; i++, k += 3) {
    stand(i, spot);
    if (!(abs(spot.x) + abs(spot.y) < 1e30)) throw faraway;
    at[k] = spot.x + ox, at[k + 1] = laid ? oy : spot.y + oy, at[k + 2] = laid ? oz - spot.y : oz;
    if (turn !== "Upright") rotation[k + (laid ? 1 : 2)] = spot.lean;
  }
  if (!(max(abs(ox), abs(oy), abs(oz)) < 1e30)) throw faraway;
  return createPoints(element.fields, columns);
}
