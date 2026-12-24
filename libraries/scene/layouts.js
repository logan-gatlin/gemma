import { number, string, struct, transforms, vector } from "@gemma/core";
import { measure } from "@gemma/graphics";

const { abs, atan2, floor, max, PI } = Math;
export const limit = 10_000;

export const element = struct({
  id: string(), order: number(), index: number(), position: vector(3), rotation: vector(3),
}, "place");

export const layouts = ["Line", "Ring", "Grid", "Path"];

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

export function arrange({ layout, guide, ...settings }) {
  const { plane, turn, position } = settings, { lay, turn: turnBy } = planes[plane];
  if (Object.values(settings).includes(null) || layout === "Path" && !guide) return {};
  if (total(layout, settings) > limit) return { fault: "At most " + limit.toLocaleString("en") };
  const origin = layout === "Path" ? [0, 0, 0] : originOf(position, plane), places = stands[layout]({ ...settings, guide });
  const last = max(1, places.length - 1), tidy = v => v.map(n => n + 0);
  const elements = places.map(({ id, at, lean }, i) => ({
    id, order: i, index: i / last, position: tidy(lay(at).map((n, axis) => n + origin[axis])),
    rotation: turn === "Upright" ? [0, 0, 0] : tidy(turnBy(lean)),
  }));
  return elements.every(({ position }) => position.every(n => abs(n) < 1e30)) ? { elements } : { fault: "Too large" };
}
