import { atMost, color, createPoints, memo, number, optional, transforms, vector } from "@gemma/core";
import { columnOf } from "@gemma/graphics/pass.js";
import { copiesAt, geometryOf, isMesh, recipeOf } from "./copies.js";
import { breadth, namedDots } from "./dots.js";
import { numbersOf } from "./moved.js";
import { anglesOf, placesOf, rowsAt, seatsOf, whole, withoutGaps } from "./places.js";
import { row } from "./on-card.js";
import { product, rowOf, rowsOf, still, transformAt } from "./recipe.js";
import { sizesOf } from "./shapes.js";

const { hypot } = Math, most = 10_000;
export const wide = 14, asleep = 13;

export const places = { position: vector(3), rotation: vector(3), scale: vector(3), id: number(), color: optional(color()), opacity: optional(number()) };
const asked = { start: vector(7), stretch: vector(9), form: number(), id: number(), part: number() };

let serial = 0;
const round = { form: serial, dot: breadth / 2 }, positionOf = table => numbersOf(placesOf(table), "position");
const formOf = memo(geometry => ({
  form: ++serial,
  ...(geometry.links ? { position: Float32Array.from(positionOf(geometry.points)), ends: ["from", "to"].map(name => Float64Array.from(numbersOf(geometry.links, name))), width: geometry.width }
    : { position: numbersOf(geometry, "position") }),
}));

function tablesOf(thing) {
  const geometry = geometryOf(thing), recipe = recipeOf(geometry), base = recipe?.base ?? geometry;
  const own = isMesh(base) ? [[base, ["position"]]] : base.links ? [[placesOf(base.points), ["position"]], [base.links, ["from", "to"]]] : [[placesOf(base), Object.keys(whole)]];
  return [...own, ...recipe?.onCard ? [[recipe.laid.table, ["spots"]]] : []];
}
const lent = memo(things => things.filter(Boolean).flatMap(tablesOf).flatMap(([table, names]) => names.map(name => columnOf(table, name))).filter(column => column.desk));
export function onCard(things) {
  const columns = lent(things);
  columns.forEach(column => column.fetch());
  return columns.length > 0;
}

const idsOf = ({ points } = {}) => points?.id === "number";
const empty = { rows: [], count: 0, length: 1 };
const partOf = memo(thing => {
  const geometry = geometryOf(thing), recipe = recipeOf(geometry), dots = !isMesh(geometry) && !geometry.links, named = dots ? withoutGaps(geometry) : recipe?.places[0];
  const own = dots ? rowsOf(placesOf(named), [0, 0, 0]) : recipe?.laid.rows ?? still, rows = thing.placement ? product(rowOf(thing.placement), own) : own;
  const base = recipe?.base ?? geometry, count = rows.length / row;
  return {
    rows, dots, copied: !!recipe, count, length: dots ? geometry.length : count, seats: dots ? seatsOf(geometry) : null,
    form: dots ? round : base.links || base.vertices ? formOf(base) : null, ids: idsOf(named) ? numbersOf(named, "id") : null, each: recipe?.each ?? 1,
  };
});

function quarter([a, b, c], [d, e, f], [g, h, i]) {
  const ways = [[f - h, g - c, b - d, 1 + a + e + i], [1 + a - e - i, b + d, g + c, f - h], [b + d, 1 - a + e - i, f + h, g - c], [g + c, f + h, 1 - a - e + i, b - d]];
  const best = ways.reduce((best, way, k) => way[(k + 3) % 4] > best[0] ? [way[(k + 3) % 4], way] : best, [0, ways[0]])[1], long = hypot(...best);
  return best.map(n => n / long);
}

function settle(rows, at, start, stretch, i) {
  const frame = transformAt(rows, at), { x, y, z } = transforms.rotation(frame);
  start.set([...frame.origin, ...quarter(x, y, z)], 7 * i);
  [frame.x, frame.y, frame.z].forEach((side, k) => [x, y, z].forEach((way, n) => {
    stretch[9 * i + 3 * k + n] = side[0] * way[0] + side[1] * way[1] + side[2] * way[2];
  }));
}

export const gathered = memo(things => {
  const parts = things.map(thing => thing ? partOf(thing) : empty), count = parts.reduce((sum, part) => sum + part.count, 0);
  atMost(count, most, "objects");
  const start = new Float64Array(7 * count), stretch = new Float64Array(9 * count), form = new Float64Array(count), id = new Float64Array(count).fill(-1), from = new Float64Array(count);
  const scale = new Float64Array(3 * count), color = new Float64Array(4 * count), opacity = new Float64Array(count), forms = new Map(), seats = [];
  let i = 0, tinted = false, faded = false;
  for (const [index, part] of parts.entries()) {
    const own = new Array(part.length).fill(-1);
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
    things, parts, count, forms, seats, order: seats.flat(), asked: createPoints(asked, { start, stretch, form, id, part: from }, count),
    looks: createPoints(Object.fromEntries(Object.keys(looks).map(name => [name, whole[name]])), looks, count),
  };
});

export const bodiesOf = table => Object.fromEntries(Object.keys(asked).map(name => [name, columnOf(table, name)]));

function formerly(before, rows) {
  const known = new Map();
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

export function match(old, now, before, rows) {
  if (old === now) return null;
  const last = old ? bodiesOf(old) : { start: [], id: [] }, next = bodiesOf(now), from = new Int32Array(now.length).fill(-1), partOf = old ? formerly(before, rows) : [];
  const same = (i, k) => next.id[i] < 0 && last.id[k] < 0 ? next.start.subarray(7 * i, 7 * i + 7).every((n, at) => n === last.start[7 * k + at]) : next.id[i] === last.id[k] && partOf[next.part[i]] === last.part[k];
  const free = [];
  for (let k = 0; k < last.id.length; k++) if (k < from.length && same(k, k)) from[k] = k;
  else free.push(k);
  if (free.length) {
    const waiting = new Map(), nameOf = ({ id, start }, i, part) => id[i] < 0 ? start.subarray(7 * i, 7 * i + 7).join() : part + ":" + id[i];
    for (const k of free.reverse()) {
      const name = nameOf(last, k, last.part[k]);
      if (waiting.has(name)) waiting.get(name).push(k);
      else waiting.set(name, [k]);
    }
    for (let i = 0; i < from.length; i++) if (from[i] < 0) from[i] = waiting.get(nameOf(next, i, partOf[next.part[i]]))?.pop() ?? -1;
  }
  return from;
}

export function driven(old, now, from) {
  if (!old || !from) return 0;
  const last = bodiesOf(old), next = bodiesOf(now);
  return from.reduce((sum, k, i) => sum + (k < 0 && next.id[i] < 0 && last.id[i] < 0 && next.form[i] === last.form[i]), 0);
}

export function reformed(old, now, from) {
  if (!old) return null;
  const last = bodiesOf(old), next = bodiesOf(now);
  return Uint8Array.from(from, (k, i) => {
    if (k < 0 || next.form[i] !== last.form[k]) return 1;
    for (let n = 0; n < 9; n++) if (next.stretch[9 * i + n] !== last.stretch[9 * k + n]) return 1;
    return 0;
  });
}

function turned(body, at, way) {
  const x = body[at + 3], y = body[at + 4], z = body[at + 5], w = body[at + 6];
  way[0] = 1 - 2 * (y * y + z * z), way[1] = 2 * (x * y + w * z), way[2] = 2 * (x * z - w * y);
  way[3] = 2 * (x * y - w * z), way[4] = 1 - 2 * (x * x + z * z), way[5] = 2 * (y * z + w * x);
  way[6] = 2 * (x * z + w * y), way[7] = 2 * (y * z - w * x), way[8] = 1 - 2 * (x * x + y * y);
}

export function placed({ things, parts, count, seats, order, asked, looks }, body, id) {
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
  const table = createPoints({ position: vector(3), rotation: vector(3), ...looks.points, id: number() }, { position, rotation, ...looks.columns, id }, count);
  const places = order.length > count ? rowsAt(table, order) : table;
  let first = 0;
  const objects = things.map((thing, i) => {
    if (!thing) return null;
    const { dots, copied } = parts[i], from = first, { geometry, material } = thing.geometry ? thing : { geometry: thing }, look = material && { material };
    first += parts[i].count;
    if (dots) return { ...look, geometry: namedDots(seats[i].length === order.length ? places : rowsAt(table, seats[i])) };
    const own = all.subarray(row * from, row * first);
    return copied ? { ...look, geometry: copiesAt(geometry, own) } : { ...look, geometry, placement: transformAt(own, 0) };
  });
  return { objects, places };
}

export const unmoved = things => things.map(thing => !thing || thing.geometry ? thing : { geometry: thing });

export function tally(rows, { parts }) {
  let at = 0;
  return sizesOf(rows).map(size => parts.slice(at, at += size).reduce((sum, { count }) => sum + count, 0));
}
