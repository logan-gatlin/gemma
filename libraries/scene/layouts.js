import { number, string, struct, transforms, vector } from "@gemma/core";
import { measure } from "@gemma/graphics";
import { positionOf } from "@gemma/motion/elements.js";

const { abs, atan2, floor, max, PI } = Math;
export const limit = 10_000;

export const element = struct({
  id: string(), order: number(), index: number(), position: vector(3), rotation: vector(3),
}, "place");

const uses = {
  Line: ["count", "spacing", "angle", "position"],
  Ring: ["count", "radius", "angle", "position"],
  Grid: ["count", "rows", "spacing", "angle", "position"],
  Path: ["count"],
  Points: [],
};
export const layouts = ["Line", "Ring", "Grid"];
export const isUsed = (kind, key) => uses[kind].includes(key);
const kindOf = (layout, guide) => guide === undefined ? layout : Array.isArray(guide) ? "Points" : "Path";

const whole = n => max(0, floor(n));
export const total = (kind, { count, rows }) => kind === "Grid" ? whole(count) * whole(rows) : whole(count);

const planes = {
  Wall: { lay: ([x, y]) => [x, y, 0], turn: lean => [0, 0, lean] },
  Floor: { lay: ([x, y]) => [x, 0, -y], turn: lean => [0, lean, 0] },
};
export const planeNames = Object.keys(planes);
export const originOf = (position, plane) => position.length === 2 ? planes[plane].lay(position) : position;

const turned = (degrees, v) => transforms.direction(transforms.from({ rotation: degrees }), v);
const middle = count => (count - 1) / 2;

const stands = {
  Line({ count, spacing, angle }) {
    const n = whole(count), step = spacing[0] ?? spacing;
    return Array.from({ length: n }, (_, i) => ({ id: String(i), at: turned(angle, [(i - middle(n)) * step, 0]), lean: angle }));
  },
  Ring({ count, radius, angle, plane }) {
    const n = whole(count), outward = plane === "Floor" ? 90 : -90;
    return Array.from({ length: n }, (_, i) => {
      const around = angle + 360 * i / n;
      return { id: String(i), at: turned(around, [radius, 0]), lean: around + outward };
    });
  },
  Grid({ count, rows, spacing, angle }) {
    const columns = whole(count), lines = whole(rows), [across, down] = [spacing[0] ?? spacing, spacing[1] ?? spacing];
    return Array.from({ length: columns * lines }, (_, i) => {
      const column = i % columns, row = floor(i / columns);
      const at = [(column - middle(columns)) * across, (middle(lines) - row) * down];
      return { id: column + "," + row, at: turned(angle, at), lean: angle };
    });
  },
  Path({ guide, count }) {
    const rulers = guide.contours.map(contour => ({ ...measure(contour), open: contour.closed ? 0 : 1 }));
    const shares = share(rulers, whole(count));
    return rulers.flatMap(({ length, at, open }, line) => Array.from({ length: shares[line] }, (_, i) => {
      const { position, tangent: [x, y] } = at(length * i / max(1, shares[line] - open));
      return { id: line + "," + i, at: position, lean: atan2(y, x) * 180 / PI };
    }));
  },
};

function share(rulers, count) {
  const shares = rulers.map(() => 0);
  if (!rulers.some(({ length }) => length > 0)) return shares;
  if (rulers.length === 1) return [count];
  const step = ({ length, open }, n) => length / (max(0, n - open) + 0.5), steps = rulers.map(ruler => step(ruler, 0));
  for (let left = count; left; left--) {
    let next = 0;
    for (let i = 1; i < steps.length; i++) if (steps[i] > steps[next]) next = i;
    steps[next] = step(rulers[next], ++shares[next]);
  }
  return shares;
}

function points({ guide, plane }) {
  const given = key => guide.map(point => point?.[key]), some = list => list.some(value => value !== undefined);
  const ids = given("id").map(id => typeof id === "number" ? String(id) : id), orders = given("order"), rotations = given("rotation");
  if (some(ids)) {
    if (!ids.every(id => typeof id === "string")) return "ID missing";
    if (new Set(ids).size < ids.length) return "ID repeated";
  }
  if (some(orders) && !orders.every(Number.isFinite)) return "Order missing";
  const result = [];
  for (const [i, point] of guide.entries()) {
    const position = positionOf(point), rotation = rotations[i] ?? 0;
    if (!position) return "Position missing";
    const { lay, turn } = (point.position ?? point).length === 3 ? { ...planes.Wall, lay: at => at } : planes[plane];
    const angles = typeof rotation === "number" ? turn(rotation) : rotation;
    if (angles.length !== 3 || !angles.every(Number.isFinite)) return "Rotation missing";
    result.push({ id: ids[i] ?? String(i), order: orders[i] ?? i, position: lay(position), rotation: angles });
  }
  return result;
}

export function arrange({ layout, guide, ...settings }) {
  if (guide === null) return {};
  const kind = kindOf(layout, guide), { plane, turn, position } = settings, { lay, turn: turnBy } = planes[plane];
  if (uses[kind].some(key => settings[key] === null)) return { kind };
  if ((kind === "Points" ? guide.length : total(kind, settings)) > limit) return { kind, fault: "At most " + limit.toLocaleString("en") };
  let places;
  if (kind === "Points") {
    places = points({ guide, plane });
    if (typeof places === "string") return { kind, fault: places };
  } else {
    const origin = isUsed(kind, "position") ? originOf(position, plane) : [0, 0, 0];
    places = stands[kind]({ ...settings, guide }).map(({ id, at, lean }, order) =>
      ({ id, order, position: lay(at).map((n, axis) => n + origin[axis]), rotation: turnBy(lean) }));
  }
  const last = max(1, places.length - 1), tidy = v => v.map(n => n + 0);
  const elements = places.map(({ id, order, position, rotation }, i) => ({
    id, order, index: i / last, position: tidy(position), rotation: turn === "Upright" ? [0, 0, 0] : tidy(rotation),
  }));
  if (!elements.every(({ position }) => position.every(n => abs(n) < 1e30))) return { kind, fault: "Too large" };
  return { kind, elements };
}
