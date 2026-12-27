import { number, points, string, vector, type Numbers, type Vector2, type Vector3 } from "@gemma/core";
import { atMost, filled, keysOf, spaces } from "@gemma/core/internal.ts";
import { layersOf, together } from "@gemma/graphics";
import { ruler, type Path } from "@gemma/graphics/knots.ts";
import { isFlat, scatter, type Guide } from "./scatter.ts";
import { fitting, stopAt } from "./trace.ts";
import type { Drawing } from "@gemma/graphics/drawing.ts";
import { about, fromRecord } from "@gemma/graphics/pass.ts";

export type Layout = typeof layouts[number];
export type Plane = keyof typeof planes;
interface Count { readonly count: number; readonly rows: number; readonly items?: { readonly length: number } | null }
export interface Setting extends Count {
  readonly spacing: number | Numbers; readonly radius: number; readonly rotation: number; readonly plane: Plane; readonly turn: string; readonly position: Vector2 | Vector3; readonly seed: number;
}
interface Spot { x: number; y: number; lean: number }
interface Stand { readonly length: number; id(i: number): string; stand(i: number, spot: Spot): void }
type Standing = Setting & { readonly length: number; readonly guide: Guide | null };
const { abs, atan2, floor, max, PI } = Math;
export const limit = 1_000_000;
const faraway = "The numbers are too large";

export const fields = { id: string(), order: number(), index: number(), position: vector(3), rotation: vector(3) };

export const layouts = ["Line", "Ring", "Grid", "Path", "Scatter"] as const;

const whole = (n: number) => max(0, floor(n));
export const total = (kind: Layout, { count, rows, items }: Count) => items ? items.length : kind === "Grid" ? whole(count) * whole(rows) : whole(count);

export function sized(kind: Layout, { count, rows, items }: Count) {
  if (!items) return { count, rows };
  return kind === "Grid" ? { count, rows: Math.ceil(items.length / max(1, whole(count))) } : { count: items.length, rows };
}

const planes = { Wall: ([x, y]: Vector2): Vector3 => [x, y, 0], Floor: ([x, y]: Vector2): Vector3 => [x, 0, -y] };
export const planeNames = keysOf(planes);
export const originOf = (position: Vector2 | Vector3, plane: Plane) => position.length === 2 ? planes[plane](position) : position;

export const lineOf = (guide: Path | Drawing) => "layers" in guide ? together(layersOf(guide).map(({ path }) => path)) : guide;

const middle = (count: number) => (count - 1) / 2, way = new Float64Array(9);
export const gap = (spacing: number | Numbers, i: number) => typeof spacing === "number" ? spacing : spacing[i];

const stands: Record<Exclude<Layout, "Scatter">, (settings: Standing) => Stand> = {
  Line({ length, spacing, rotation }) {
    const step = gap(spacing, 0), [x, y] = spaces.axes(0, 0, rotation, way);
    return { length, id: String, stand(i, spot) {
      const along = (i - middle(length)) * step;
      spot.x = x * along, spot.y = y * along, spot.lean = rotation;
    } };
  },
  Ring({ length, radius, rotation, plane }) {
    const outward = plane === "Floor" ? 90 : -90;
    return { length, id: String, stand(i, spot) {
      const around = rotation + 360 * i / length;
      spaces.axes(0, 0, around, way);
      spot.x = way[0] * radius, spot.y = way[1] * radius, spot.lean = around + outward;
    } };
  },
  Grid({ length, count, spacing, rotation }) {
    const columns = max(1, whole(count)), lines = Math.ceil(length / columns), [across, down] = [gap(spacing, 0), gap(spacing, 1)];
    const [a, b, , c, d] = spaces.axes(0, 0, rotation, way);
    return { length, id: i => i % columns + "," + floor(i / columns), stand(i, spot) {
      const column = i % columns, u = (column - middle(columns)) * across, v = (middle(lines) - (i - column) / columns) * down;
      spot.x = a * u + c * v, spot.y = b * u + d * v, spot.lean = rotation;
    } };
  },
  Path({ guide, length: count }) {
    if (!guide || !isFlat(guide)) throw "A mesh has no path";
    const rulers = fitting(lineOf(guide)).contours.map(contour => ({ ...ruler(contour), open: contour.closed ? 0 : 1 }));
    const shares = share(rulers, count);
    const spots = rulers.flatMap((ruler, line) => Array.from({ length: shares[line] }, (_, i) =>
      ({ id: line + "," + i, ...stopAt(ruler, ruler.length * i / max(1, shares[line] - ruler.open)) })));
    return { length: spots.length, id: i => spots[i].id, stand(i, spot) {
      const { x, y, tx, ty } = spots[i];
      spot.x = x, spot.y = y, spot.lean = atan2(ty, tx) * 180 / PI;
    } };
  },
};

const sum = (numbers: Numbers) => numbers.reduce((all, n) => all + n, 0);
function share(rulers: readonly { readonly length: number; readonly open: number }[], count: number) {
  const long = sum(rulers.map(({ length }) => length)), sure = count - sum(rulers.map(({ open }) => open + 0.5));
  if (!long) return rulers.map(() => 0);
  const shares = rulers.map(({ length, open }) => {
    const n = sure > 0 ? floor(length / long * sure + 0.5) : 0;
    return n && n + open;
  });
  const step = ({ length, open }: typeof rulers[number], n: number) => length / (max(0, n - open) + 0.5), steps = rulers.map((ruler, i) => step(ruler, shares[i]));
  for (let left = count - sum(shares); left; left--) {
    let next = 0;
    for (let i = 1; i < steps.length; i++) if (steps[i] > steps[next]) next = i;
    steps[next] = step(rulers[next], ++shares[next]);
  }
  return shares;
}

let last: { readonly length: number; readonly columns: { readonly id: object; readonly order: object; readonly index: object } } | undefined;
function numbered(length: number, id: (i: number) => string) {
  if (id === String && last?.length === length) return last.columns;
  const order = new Float64Array(length), index = new Float64Array(length);
  for (let i = 0; i < length; i++) order[i] = i, index[i] = i / max(1, length - 1);
  const { columns } = about(fromRecord(points({ id: string(), order: number(), index: number() }), { length, id: Array.from({ length }, (_, i) => id(i)), order, index }));
  if (id === String) last = { length, columns };
  return columns;
}

type Chosen = Pick<Setting, "plane" | "turn"> & { readonly layout: Layout };
type Sizes = { readonly [K in Exclude<keyof Setting, "plane" | "turn">]?: Setting[K] | null };
export function arrange({ layout, plane, turn, guide = null, items, count = 0, rows = 0, spacing = 0, radius = 0, rotation: turned = 0, position = [0, 0, 0], seed = 0 }: Chosen & Sizes & { readonly guide?: Guide | null }) {
  const settings = { plane, turn, count, rows, spacing, radius, rotation: turned, position, seed };
  if (!filled(settings) || items === null || (layout === "Path" || layout === "Scatter") && !guide) return null;
  const laid = plane === "Floor", wanted = total(layout, { ...settings, items });
  atMost(wanted, limit, "places");
  if (layout === "Scatter") {
    const { length, ...columns } = scatter(guide as Guide, { count: wanted, seed: settings.seed, laid, follow: turn !== "Upright" });
    return fromRecord(points(fields), { length, ...numbered(length, String), ...columns });
  }
  const [ox, oy, oz] = layout === "Path" ? [0, 0, 0] : originOf(settings.position, plane);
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
  return fromRecord(points(fields), { length, ...columns });
}
