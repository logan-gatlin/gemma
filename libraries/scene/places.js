import { array, atMost, clamp, color, createPoints, literal, memo, number, optional, points, readBuffer, struct, transforms, union, vector } from "@gemma/core";
import { lookOf, mapped } from "@gemma/graphics/drawing.js";
import { columnOf } from "@gemma/graphics/pass.js";
import { positionOf } from "@gemma/motion/elements.js";
import { limit } from "./layouts.js";

const { abs, atan2, floor, hypot, max, PI } = Math;

const point = union(number(), array(number()));
export const place = {
  position: point, rotation: optional(union(number(), vector(3))), scale: optional(union(number(), vector(2), vector(3))),
  color: optional(color()), opacity: optional(number()),
};
export const named = { ...place, id: optional(number()) };
export const spot = union(point, struct(place, "place")), spots = points(place, "place"), spotsShape = union(spots, array(union(spot, literal(null))));
export const whole = { position: vector(3), rotation: vector(3), scale: vector(3), color: color(4), opacity: number() };

const cells = {
  position: positionOf,
  rotation: (turn = 0) => typeof turn === "number" ? [0, 0, turn] : turn,
  scale: (size = 1) => typeof size === "number" ? [size, size, size] : [size[0], size[1], size[2] ?? 1],
  color: paint => paint ? [paint[0], paint[1], paint[2], clamp(paint[3] ?? 1)] : [0, 0, 0, 0],
  opacity: (share = 1) => clamp(share),
};
const names = Object.keys(cells);
export const placeOf = item => Object.fromEntries(names.map(name => [name, cells[name](item[name])]));

function vectorsOf(places, name) {
  if (!places) return [];
  const data = readBuffer(places, name), { items, length } = places.points[name];
  return items ? Array.from({ length: places.length }, (_, i) => Array.from(data.subarray(length * i, length * (i + 1)))) : Array.from(data);
}

const widthOf = type => type.items ? type.length : 1;
const tidied = Object.fromEntries(names.map(name => [name, new WeakMap()])), blanks = {};
function fits(name, data) {
  const width = widthOf(whole[name]), last = name === "color" ? 3 : name === "opacity" ? 0 : -1;
  for (let i = 0; i < data.length; i++) {
    const n = data[i];
    if (n !== n || i % width === last && !(n >= 0 && n <= 1)) return false;
  }
  return true;
}
const laid = (name, list) => list.flatMap(x => cells[name](Number.isNaN(x?.[0] ?? x) ? undefined : x) ?? [NaN, NaN, NaN]);
const made = (name, list) => createPoints({ [name]: whole[name] }, { [name]: laid(name, list) }).columns[name];
function tidyColumn(places, name) {
  const { length, points: { [name]: type }, columns: { [name]: own } } = places;
  if (!own) {
    if (blanks[name]?.length !== length) blanks[name] = { length, column: made(name, new Array(length).fill()) };
    return blanks[name].column;
  }
  if (!tidied[name].has(own))
    tidied[name].set(own, type.items === whole[name].items && type.length === whole[name].length && (columnOf(places, name).desk || fits(name, readBuffer(places, name)))
      ? own : made(name, vectorsOf(places, name)));
  return tidied[name].get(own);
}
const holed = data => !data.desk && data.includes(Array.isArray(data) ? undefined : NaN), isGap = (position, i) => Number.isNaN(position[3 * i]);
function emptied(places) {
  const position = columnOf(places, "position");
  if (!holed(position)) return places;
  const columns = Object.fromEntries(names.map(name => [name, readBuffer(places, name)]));
  for (let i = 0; i < places.length; i++) if (isGap(position, i)) for (const name of names) {
    const width = widthOf(whole[name]);
    columns[name].fill(NaN, width * i, width * (i + 1));
  }
  return createPoints(places.points, { ...places.columns, ...columns }, places.length);
}
export const placesOf = memo(elements => {
  const listed = Array.isArray(elements) && elements.map(element => element?.position === undefined ? { position: element } : element);
  return emptied(listed ? createPoints(whole, Object.fromEntries(names.map(name => [name, laid(name, listed.map(item => item[name]))])))
    : createPoints({ ...elements.points, ...whole }, { ...elements.columns, ...Object.fromEntries(names.map(name => [name, tidyColumn(elements, name)])) }, elements.length, elements));
});

export const isFrames = elements => !elements.points && !!elements.find(item => item !== null)?.origin;

export function rowsAt(table, rows) {
  const given = Object.entries(table.points).filter(([, type]) => type === "number" || type.items === "number");
  return createPoints(Object.fromEntries(given), Object.fromEntries(given.map(([name, type]) => {
    const data = readBuffer(table, name), width = widthOf(type), made = new Float64Array(width * rows.length).fill(NaN);
    rows.forEach((row, i) => { for (let k = 0; row >= 0 && k < width; k++) made[width * i + k] = data[width * row + k]; });
    return [name, made];
  })), rows.length);
}
const tableOf = elements => elements.points ? elements : placesOf(elements);
export const seatsOf = memo(elements => {
  if (!holed(columnOf(tableOf(elements), "position"))) return null;
  const position = columnOf(placesOf(elements), "position");
  return [...Array(elements.length).keys()].filter(i => !isGap(position, i));
});
export const withoutGaps = memo(elements => {
  const seats = seatsOf(elements);
  return seats ? rowsAt(placesOf(elements), seats) : tableOf(elements);
});

function within(list, most) {
  for (let i = 0; i < list.length; i++) if (abs(list[i]) >= most) return false;
  return true;
}
const checked = new WeakSet(), reach = { position: 1e30, scale: 1e15 };
export function bounded(columns) {
  for (const name in reach) if (columns[name] && !within(columns[name], reach[name])) throw "The numbers are too large";
  return columns;
}
export function usable(places) {
  for (const name in reach) {
    const own = places.columns[name];
    if (!own || checked.has(own)) continue;
    const data = columnOf(places, name);
    if (!data.desk) bounded({ [name]: data });
    checked.add(own);
  }
  return places;
}

const toward = (n, rest, share) => rest + (n - rest) * share;
const sized = (n, share) => n < 0 ? toward(n, 1, share) : max(0, toward(n, 1, share));
export const part = ({ position, rotation, scale, color: [r, g, b, a], opacity }, share) => ({
  position: position.map(n => n * share), rotation: rotation.map(n => n * share), scale: scale.map(n => sized(n, share)),
  color: [r, g, b, a * clamp(share)], opacity: clamp(toward(opacity, 1, share)),
});

const still = ([a, b, c]) => !a && !b && !c;
export function anglesOf(way, to, at) {
  const level = hypot(way[5], way[8]), free = level > 1e-9;
  to[at] = (free ? atan2(way[5], way[8]) : atan2(-way[7], way[4])) * 180 / PI;
  to[at + 1] = atan2(-way[2], level) * 180 / PI;
  to[at + 2] = free ? atan2(way[1], way[0]) * 180 / PI : 0;
}

const way = new Float64Array(9), more = new Float64Array(9), both = new Float64Array(9);
function turn(own, at) {
  transforms.axes(own[at], own[at + 1], own[at + 2], way);
  for (let row = 0; row < 9; row += 3) for (let n = 0; n < 3; n++) both[row + n] = way[n] * more[row] + way[3 + n] * more[row + 1] + way[6 + n] * more[row + 2] + 0;
  anglesOf(both, own, at);
}

const changes = {
  position(own, { position: [x, y, z] }, shares, turns) {
    let a = NaN, b = NaN, c = NaN;
    for (let i = 0, at = 0; i < shares.length; i++, at += 3) {
      const share = shares[i];
      if (!share) continue;
      if (turns[at] !== a || turns[at + 1] !== b || turns[at + 2] !== c) transforms.axes(a = turns[at], b = turns[at + 1], c = turns[at + 2], way);
      const u = x * share, v = y * share, w = z * share;
      own[at] += way[0] * u + way[3] * v + way[6] * w;
      own[at + 1] += way[1] * u + way[4] * v + way[7] * w;
      own[at + 2] += way[2] * u + way[5] * v + way[8] * w;
    }
  },
  rotation(own, { rotation: [a, b, c] }, shares) {
    let last = NaN;
    for (let i = 0, at = 0; i < shares.length; i++, at += 3) {
      const share = shares[i];
      if (!share || Number.isNaN(own[at])) continue;
      if (!own[at] && !own[at + 1] && !own[at + 2]) {
        own[at] = a * share, own[at + 1] = b * share, own[at + 2] = c * share;
        continue;
      }
      if (share !== last) transforms.axes(a * share, b * share, c * share, more), last = share;
      turn(own, at);
    }
  },
  scale(own, { scale }, shares) {
    for (let i = 0; i < own.length; i++) own[i] *= sized(scale[i % 3], shares[floor(i / 3)]);
  },
  color(own, { color, colors }, shares) {
    for (let i = 0, at = 0; i < shares.length; i++, at += 4) {
      const [r, g, b, a] = colors ? colors[i] : color, over = a * clamp(shares[i]), all = over + own[at + 3] * (1 - over), share = all && over / all;
      own[at] += (r - own[at]) * share, own[at + 1] += (g - own[at + 1]) * share, own[at + 2] += (b - own[at + 2]) * share, own[at + 3] = all;
    }
  },
  opacity(own, { opacity }, shares) {
    for (let i = 0; i < own.length; i++) own[i] *= clamp(toward(opacity, 1, shares[i]));
  },
};

export function moved(places, by, shares) {
  atMost(places.length, limit, "places");
  usable(places);
  const active = {
    position: !still(by.position), rotation: !still(by.rotation), scale: by.scale.some(n => n !== 1), color: !!by.colors || by.color[3] > 0, opacity: by.opacity < 1,
  };
  const columns = Object.fromEntries(names.filter(name => active[name]).map(name => [name, readBuffer(places, name)]));
  for (const name in columns) changes[name](columns[name], by, shares, active.position && readBuffer(places, "rotation"));
  bounded(columns);
  const made = createPoints(places.points, { ...places.columns, ...columns }, places.length, columns.position ? undefined : places);
  for (const name in reach) checked.add(made.columns[name]);
  return made;
}

export function drawnAt({ layers }, { x, y, origin }, [r, g, b, share], opacity) {
  if (!opacity || x[0] * y[1] === x[1] * y[0]) return [];
  const mix = ([u, v, w, a]) => [u + (r - u) * share, v + (g - v) * share, w + (b - w) * share, a * opacity];
  const paint = value => !share && opacity === 1 ? value : Array.isArray(value) ? mix(value)
    : { ...value, stops: value.stops.map(([at, ...rest]) => [at, ...mix(rest)]) };
  return mapped({ layers }, [x[0], x[1], y[0], y[1], origin[0], origin[1]]).layers.map(layer => {
    const { fill, stroke } = lookOf(layer);
    return { path: layer.path, ...(fill && { fill: paint(fill) }), ...(stroke && { stroke: { ...stroke, paint: paint(stroke.paint) } }) };
  });
}
