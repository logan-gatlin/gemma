import { color, createPoints, number, optional, plural, transforms, vector } from "@gemma/core";
import { columnOf } from "@gemma/graphics/pass.js";
import { copiesAt, geometryOf, isMesh, recipeOf } from "./copies.js";
import { breadth } from "./dots.js";
import { numbersOf } from "./moved.js";
import { placesOf, whole } from "./places.js";
import { product, row, rowOf, rowsOf, still, transformAt } from "./recipe.js";
import { listOf } from "./shapes.js";
import { once } from "./surface.js";

const { atan2, hypot, PI } = Math, most = 10_000, degrees = 180 / PI;
export const wide = 14, asleep = 13;

export const places = { position: vector(3), rotation: vector(3), scale: vector(3), id: number(), color: optional(color()), opacity: optional(number()) };
const asked = { start: vector(7), stretch: vector(9), form: number(), id: number() };

let serial = 0;
const round = { form: serial, dot: breadth / 2 }, positionOf = table => numbersOf(placesOf(table), "position");
const formOf = once(geometry => ({
  form: ++serial,
  ...(geometry.links ? { position: Float32Array.from(positionOf(geometry.points)), ends: ["from", "to"].map(name => Float64Array.from(numbersOf(geometry.links, name))), width: geometry.width }
    : { position: numbersOf(geometry, "position") }),
}));

function tablesOf(thing) {
  const geometry = geometryOf(thing), { base, places } = recipeOf(geometry) ?? { base: geometry, places: [] };
  const own = isMesh(base) ? [[base, ["position"]]] : base.links ? [[placesOf(base.points), ["position"]], [base.links, ["from", "to"]]] : [[placesOf(base), Object.keys(whole)]];
  return [...own, ...places.filter(({ points }) => points).map(table => [placesOf(table), Object.keys(whole)])];
}
const lent = once(things => listOf(things).filter(Boolean).flatMap(tablesOf).flatMap(([table, names]) => names.map(name => columnOf(table, name))).filter(column => column.desk));
export function onCard(things) {
  const columns = lent(things);
  columns.forEach(column => column.fetch());
  return columns.length > 0;
}

const idsOf = ({ points } = {}) => points?.id === "number";
const partOf = once(thing => {
  const geometry = geometryOf(thing), recipe = recipeOf(geometry), dots = !isMesh(geometry) && !geometry.links;
  const own = dots ? rowsOf(placesOf(geometry), [0, 0, 0]) : recipe?.rows ?? still, named = dots ? geometry : recipe?.places[0];
  const rows = thing.placement ? product(rowOf(thing.placement), own) : own, base = recipe?.base ?? geometry;
  return {
    rows, dots, copied: !!recipe, count: rows.length / row, form: dots ? round : base.links || base.vertices ? formOf(base) : null,
    ids: idsOf(named) ? numbersOf(named, "id") : null, each: recipe?.each ?? 1,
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

export const gathered = once(given => {
  const things = listOf(given), parts = things.map(thing => thing && partOf(thing)), count = parts.reduce((sum, part) => sum + (part?.count ?? 0), 0);
  if (count > most) throw `These are ${plural(count, "object")}. At most ${most.toLocaleString("en")} work.`;
  const start = new Float64Array(7 * count), stretch = new Float64Array(9 * count), form = new Float64Array(count), id = new Float64Array(count).fill(-1);
  const scale = new Float64Array(3 * count), color = new Float64Array(4 * count), opacity = new Float64Array(count), forms = new Map();
  let i = 0, tinted = false, faded = false;
  for (const part of parts) if (part) {
    if (part.form) forms.set(part.form.form, part.form);
    for (let k = 0, at = 0; k < part.count; k++, i++, at += row) {
      settle(part.rows, at, start, stretch, i);
      form[i] = part.form?.form ?? -1;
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
    things, parts, count, forms, asked: createPoints(asked, { start, stretch, form, id }, count),
    looks: createPoints(Object.fromEntries(Object.keys(looks).map(name => [name, whole[name]])), looks, count),
  };
});

export const bodiesOf = table => Object.fromEntries(Object.keys(asked).map(name => [name, columnOf(table, name)]));

export function match(old, now) {
  if (old === now) return null;
  const last = old ? bodiesOf(old) : { start: [], id: [] }, next = bodiesOf(now), from = new Int32Array(now.length).fill(-1);
  const same = (i, k) => next.id[i] < 0 && last.id[k] < 0 ? next.start.subarray(7 * i, 7 * i + 7).every((n, at) => n === last.start[7 * k + at]) : next.id[i] === last.id[k];
  const free = [];
  for (let k = 0; k < last.id.length; k++) if (k < from.length && same(k, k)) from[k] = k;
  else free.push(k);
  if (free.length) {
    const waiting = new Map(), nameOf = ({ id, start }, i) => id[i] < 0 ? start.subarray(7 * i, 7 * i + 7).join() : id[i];
    for (const k of free.reverse()) {
      const name = nameOf(last, k);
      if (waiting.has(name)) waiting.get(name).push(k);
      else waiting.set(name, [k]);
    }
    for (let i = 0; i < from.length; i++) if (from[i] < 0) from[i] = waiting.get(nameOf(next, i))?.pop() ?? -1;
  }
  return from;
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

export function placed({ things, parts, count, asked, looks }, body, id) {
  const { stretch } = bodiesOf(asked), position = new Float64Array(3 * count), rotation = new Float64Array(3 * count), way = new Float64Array(9);
  const all = new Float64Array(row * count);
  let i = 0;
  for (const part of parts) if (part) {
    if (!part.dots) all.set(part.rows, row * i);
    for (const end = i + part.count; i < end; i++) {
      const at = wide * i, to = row * i, own = 9 * i;
      turned(body, at, way);
      for (let n = 0; n < 3; n++) {
        position[3 * i + n] = all[to + 12 + n] = body[at + n];
        for (let k = 0; k < 3; k++) all[to + 4 * k + n] = way[n] * stretch[own + 3 * k] + way[3 + n] * stretch[own + 3 * k + 1] + way[6 + n] * stretch[own + 3 * k + 2];
      }
      const level = hypot(way[5], way[8]), free = level > 1e-9;
      rotation[3 * i] = (free ? atan2(way[5], way[8]) : atan2(-way[7], way[4])) * degrees;
      rotation[3 * i + 1] = atan2(-way[2], level) * degrees;
      rotation[3 * i + 2] = free ? atan2(way[1], way[0]) * degrees : 0;
    }
  }
  const spots = createPoints({ position: vector(3), rotation: vector(3), ...looks.points }, { position, rotation, ...looks.columns }, count);
  let first = 0;
  const objects = things.map((thing, i) => {
    if (!thing) return null;
    const { dots, copied } = parts[i], from = first, { placement, rig, ...rest } = thing.geometry ? thing : { geometry: thing };
    first += parts[i].count;
    if (dots) return { ...rest, geometry: parts[i].count === count ? spots : cut(spots, from, first) };
    const own = all.subarray(row * from, row * first);
    return copied ? { ...rest, geometry: copiesAt(rest.geometry, own) } : { ...rest, placement: transformAt(own, 0) };
  });
  return { objects, places: createPoints({ ...spots.points, id: number() }, { ...spots.columns, id }, count) };
}

const widthOf = ({ items, length }) => items ? length : 1;
const cut = (table, from, to) => createPoints(table.points, Object.fromEntries(Object.entries(table.points).map(([name, type]) =>
  [name, columnOf(table, name).subarray(widthOf(type) * from, widthOf(type) * to)])), to - from);

export const unmoved = given => listOf(given).map(thing => !thing || thing.geometry ? thing : { geometry: thing });
