import { color, number, optional, points, vector, type Fields, type Mesh, type Points, type ValueOf, type Vector3 } from "@gemma/core";
import { atMost, memo, spaces } from "@gemma/core/internal.ts";
import { about, fromRecord, isColumn } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { copiesAt, geometryOf, isMesh, placedOf, recipeOf, type Solid } from "./copies.ts";
import { breadth, namedDots } from "./dots.ts";
import { numbersOf } from "./moved.ts";
import { anglesOf, isTable, placesOf, rowsAt, seatsOf, whole, withoutGaps, type Listed } from "./places.ts";
import { row } from "./on-card.ts";
import { product, rowOf, rowsOf, still, transformAt } from "./recipe.ts";
import { objects as bodies, sizesOf, type Lines, type Thing, type Wired } from "./shapes.ts";
import type { Recipe, Seats } from "./laid.ts";
import type { Objects } from "./things.ts";

export type Form = { readonly form: number } & ({ readonly dot: number } | { readonly dot?: undefined; readonly position: Float32Array; readonly ends?: readonly Float64Array[]; readonly width?: number });
type Asked = ValueOf<typeof asked>;
type Columns = Readonly<Record<typeof names[number], Float64Array>>;
export type Placed = Points<Fields<typeof places>>;
export type Gathered = ReturnType<typeof gathered>;
export interface Rows { readonly names: readonly string[]; readonly sizes: readonly number[] }
interface Part {
  readonly rows: Float64Array; readonly dots: boolean; readonly recipe?: Recipe<Mesh>; readonly count: number; readonly length: number; readonly seats: readonly number[] | null;
  readonly form: Form | null; readonly ids: ArrayLike<number> | null; readonly each: number;
}
const { hypot } = Math, most = 10_000;
export const wide = 14, asleep = 13;

export const places = { position: vector(3), rotation: vector(3), scale: vector(3), id: number(), color: optional(color()), opacity: optional(number()) }, standing = points(places);
const names = ["start", "stretch", "form", "id", "part"] as const, asked = points({ start: vector(7), stretch: vector(9), form: number(), id: number(), part: number() });
const looking = points({ scale: whole.scale, color: optional(whole.color), opacity: optional(whole.opacity) });

let serial = 0;
const round: Form = { form: serial, dot: breadth / 2 };
const formOf = memo((geometry: Mesh | Lines): Form => ({
  form: ++serial,
  ...("links" in geometry ? { position: Float32Array.from(numbersOf(placesOf(geometry.points), "position")), ends: ["from", "to"].map(name => Float64Array.from(numbersOf(geometry.links, name))), width: geometry.width }
    : { position: numbersOf(geometry, "position") }),
}));

const columnsOf = (table: Points, names: readonly string[]) => names.map(name => columnOf(table, name));
function lentBy(thing: Solid) {
  const geometry = geometryOf(thing), recipe = recipeOf(geometry), base = recipe?.base ?? geometry, laid = recipe?.onCard ? recipe.laid : null;
  const own = isMesh(base) ? [columnOf(base, "position")] : "links" in base ? [...columnsOf(placesOf(base.points), ["position"]), ...columnsOf(base.links, ["from", "to"])] : columnsOf(placesOf(base), Object.keys(whole));
  return [...own, ...laid?.onCard ? columnsOf(laid.table, ["spots"]) : []];
}
const lent = memo((things: Objects) => things.flatMap(thing => thing ? lentBy(thing) : []).filter(column => isColumn(column)));
export function onCard(things: Objects) {
  const columns = lent(things);
  columns.forEach(column => column.fetch());
  return columns.length > 0;
}

const idsOf = (places: Seats | undefined) => places && isTable(places) && about(places).points.id?.type === "number" ? numbersOf(places, "id") : null;
const empty: Part = { rows: new Float64Array(0), dots: false, count: 0, length: 1, seats: null, form: null, ids: null, each: 1 };
const partOf = memo((thing: Solid): Part => {
  const { geometry, placement } = placedOf(thing), laidBy = (own: Float64Array) => placement ? product(rowOf(placement), own) : own;
  if (!isMesh(geometry) && !("links" in geometry)) {
    const named = withoutGaps(geometry), rows = laidBy(rowsOf(placesOf(named), [0, 0, 0]));
    return { rows, dots: true, count: rows.length / row, length: geometry.length, seats: seatsOf(geometry), form: round, ids: idsOf(named), each: 1 };
  }
  const recipe = recipeOf(geometry), rows = laidBy(recipe?.laid.rows ?? still), base = recipe?.base ?? geometry, count = rows.length / row;
  return { rows, dots: false, recipe, count, length: count, seats: null, form: "links" in base || about(base).vertices ? formOf(base) : null, ids: idsOf(recipe?.places[0]), each: recipe?.each ?? 1 };
});

function quarter([a, b, c]: Vector3, [d, e, f]: Vector3, [g, h, i]: Vector3) {
  const ways = [[f - h, g - c, b - d, 1 + a + e + i], [1 + a - e - i, b + d, g + c, f - h], [b + d, 1 - a + e - i, f + h, g - c], [g + c, f + h, 1 - a - e + i, b - d]];
  const [, best] = ways.reduce<readonly [number, readonly number[]]>((best, way, k) => way[(k + 3) % 4] > best[0] ? [way[(k + 3) % 4], way] : best, [0, ways[0]]), long = hypot(...best);
  return best.map(n => n / long);
}

function settle(rows: Float64Array, at: number, start: Float64Array, stretch: Float64Array, i: number) {
  const frame = transformAt(rows, at), { x, y, z } = spaces.rotation<3>(frame);
  start.set([...frame.origin, ...quarter(x, y, z)], 7 * i);
  [frame.x, frame.y, frame.z].forEach((side, k) => [x, y, z].forEach((way, n) => {
    stretch[9 * i + 3 * k + n] = side[0] * way[0] + side[1] * way[1] + side[2] * way[2];
  }));
}

export const gathered = memo((things: Objects) => {
  const parts = things.map(thing => thing ? partOf(thing) : empty), count = parts.reduce((sum, part) => sum + part.count, 0);
  atMost(count, most, "objects");
  const start = new Float64Array(7 * count), stretch = new Float64Array(9 * count), form = new Float64Array(count), id = new Float64Array(count).fill(-1), from = new Float64Array(count);
  const scale = new Float64Array(3 * count), color = new Float64Array(4 * count), opacity = new Float64Array(count), forms = new Map<number, Form>(), seats: number[][] = [];
  let i = 0, tinted = false, faded = false;
  for (const [index, part] of parts.entries()) {
    const own = Array<number>(part.length).fill(-1);
    seats.push(own);
    if (part.form) forms.set(part.form.form, part.form);
    for (let k = 0, at = 0; k < part.count; k++, i++, at += row) {
      own[part.seats?.[k] ?? k] = i;
      settle(part.rows, at, start, stretch, i);
      form[i] = part.form?.form ?? -1;
      from[i] = index;
      if (part.ids) id[i] = part.each * part.ids[Math.floor(k / part.each)] + k % part.each;
      for (let n = 0; n < 3; n++) scale[3 * i + n] = stretch[9 * i + 4 * n];
      for (let n = 0; n < 4; n++) color[4 * i + n] = part.rows[at + 16 + n];
      opacity[i] = part.rows[at + 3];
      tinted ||= color[4 * i + 3] > 0;
      faded ||= opacity[i] < 1;
    }
  }
  const looks = { scale, ...(tinted && { color }), ...(faded && { opacity }) };
  return {
    things, parts, count, forms, seats, order: seats.flat(), asked: fromRecord(asked, { length: count, start, stretch, form, id, part: from }),
    looks: fromRecord(looking, { length: count, ...looks }),
  };
});

export const bodiesOf = (table: Points) => Object.fromEntries(names.map(name => [name, columnOf(table, name)])) as Columns;
const nobody = new Float64Array(0), nothing: Columns = { start: nobody, stretch: nobody, form: nobody, id: nobody, part: nobody };

function formerly(before: Rows, rows: Rows) {
  const known = new Map<string, readonly [number, number]>();
  let first = 0;
  before.names.forEach((name, i) => {
    known.set(name, [first, before.sizes[i]]);
    first += before.sizes[i];
  });
  return rows.names.flatMap((name, i) => {
    const [first, size] = known.get(name) ?? [0, 0];
    return Array.from({ length: rows.sizes[i] }, (_, item) => item < size ? first + item : -1);
  });
}

export function match(old: Asked | null, now: Asked, before: Rows | null, rows: Rows) {
  if (old === now) return null;
  const last = old ? bodiesOf(old) : nothing, next = bodiesOf(now), from = new Int32Array(now.length).fill(-1), partOf = before ? formerly(before, rows) : [];
  const same = (i: number, k: number) => next.id[i] < 0 && last.id[k] < 0 ? next.start.subarray(7 * i, 7 * i + 7).every((n, at) => n === last.start[7 * k + at]) : next.id[i] === last.id[k] && partOf[next.part[i]] === last.part[k];
  const free: number[] = [];
  for (let k = 0; k < last.id.length; k++) if (k < from.length && same(k, k)) from[k] = k;
  else free.push(k);
  if (free.length) {
    const waiting = new Map<string, number[]>(), nameOf = ({ id, start }: Columns, i: number, part: number) => id[i] < 0 ? start.subarray(7 * i, 7 * i + 7).join() : part + ":" + id[i];
    for (const k of free.reverse()) {
      const name = nameOf(last, k, last.part[k]), same = waiting.get(name);
      if (same) same.push(k);
      else waiting.set(name, [k]);
    }
    for (let i = 0; i < from.length; i++) if (from[i] < 0) from[i] = waiting.get(nameOf(next, i, partOf[next.part[i]]))?.pop() ?? -1;
  }
  return from;
}

export function driven(old: Asked | null, now: Asked, from: Int32Array | null) {
  if (!old || !from) return 0;
  const last = bodiesOf(old), next = bodiesOf(now);
  return from.reduce((sum, k, i) => sum + Number(k < 0 && next.id[i] < 0 && last.id[i] < 0 && next.form[i] === last.form[i]), 0);
}

export function reformed(old: Asked | null, now: Asked, from: Int32Array) {
  if (!old) return null;
  const last = bodiesOf(old), next = bodiesOf(now);
  return Uint8Array.from(from, (k, i) => {
    if (k < 0 || next.form[i] !== last.form[k]) return 1;
    for (let n = 0; n < 9; n++) if (next.stretch[9 * i + n] !== last.stretch[9 * k + n]) return 1;
    return 0;
  });
}

function turned(body: ArrayLike<number>, at: number, way: Float64Array) {
  const x = body[at + 3], y = body[at + 4], z = body[at + 5], w = body[at + 6];
  way[0] = 1 - 2 * (y * y + z * z), way[1] = 2 * (x * y + w * z), way[2] = 2 * (x * z - w * y);
  way[3] = 2 * (x * y - w * z), way[4] = 1 - 2 * (x * x + z * z), way[5] = 2 * (y * z + w * x);
  way[6] = 2 * (x * z + w * y), way[7] = 2 * (y * z - w * x), way[8] = 1 - 2 * (x * x + y * y);
}

export function placed({ things, parts, count, seats, order, asked, looks }: Gathered, body: ArrayLike<number>, id: Float64Array) {
  const { stretch } = bodiesOf(asked), position = new Float64Array(3 * count), rotation = new Float64Array(3 * count), way = new Float64Array(9);
  const all = new Float64Array(row * count);
  let i = 0;
  for (const part of parts) {
    if (!part.dots) all.set(part.rows, row * i);
    for (const end = i + part.count; i < end; i++) {
      const at = wide * i, to = row * i, own = 9 * i;
      turned(body, at, way);
      for (let n = 0; n < 3; n++) {
        position[3 * i + n] = all[to + 12 + n] = body[at + n];
        for (let k = 0; k < 3; k++) all[to + 4 * k + n] = way[n] * stretch[own + 3 * k] + way[3 + n] * stretch[own + 3 * k + 1] + way[6 + n] * stretch[own + 3 * k + 2];
      }
      anglesOf(way, rotation, 3 * i);
    }
  }
  const table: Listed = fromRecord(standing, { length: count, position, rotation, ...about(looks).columns, id });
  const places = order.length > count ? rowsAt(table, order) : table;
  let first = 0;
  const objects = things.map((thing, i) => {
    if (!thing) return null;
    const { dots, recipe } = parts[i], from = first, { geometry, material } = placedOf(thing), look = material && { material };
    first += parts[i].count;
    if (dots) return bodies.from({ ...look, geometry: namedDots(seats[i].length === order.length ? places : rowsAt(table, seats[i])) });
    const own = all.subarray(row * from, row * first);
    return recipe && isMesh(geometry) ? bodies.from({ ...look, geometry: copiesAt(geometry, recipe, own) }) : { ...look, geometry, placement: transformAt(own, 0) };
  });
  return { objects: objects as readonly (Thing | null)[], places: places as Placed };
}

export const unmoved = (things: Objects) => things.map(thing => thing && placedOf(thing)) as readonly (Thing | null)[];

export function tally(rows: Wired, { parts }: Pick<Gathered, "parts">) {
  let at = 0;
  return sizesOf(rows).map(size => parts.slice(at, at += size).reduce((sum, { count }) => sum + count, 0));
}
