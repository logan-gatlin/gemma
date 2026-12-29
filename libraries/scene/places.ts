import { array, color, number, optional, points, struct, union, vector, type Color, type Fields, type Kind, type Numbers, type Points, type Table, type Transform, type ValueOf, type Vector3, type Vector4 } from "@gemma/core";
import { clamp, keysOf, kindsOf, memo, spaces, type Rows } from "@gemma/core/internal.ts";
import { lookOf, mapped, type Drawing, type Layer, type Paint } from "@gemma/graphics/drawing.ts";
import { about, fromRecord, isColumn, type Column } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { positionOf } from "@gemma/motion/elements.ts";
import { numbersOf } from "./moved.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { upright } from "./on-card.ts";
import { boundedColor, type Stop } from "@gemma/graphics/stops.ts";

export type Name = keyof typeof whole;
export type Place = Fields<typeof place>;
export type Listed = Points<{ readonly [name in string]?: unknown }>;
export type Places = Listed | readonly (ValueOf<typeof spot> | null)[];
export type Framed = ValueOf<typeof framesShape>;
export type Frames = readonly (Transform | null)[] | Framed;
export type Settled = ValueOf<typeof settled>;
export interface Change { readonly position: Vector3; readonly rotation: Vector3; readonly scale: Vector3; readonly color: Vector4; readonly opacity: number }
type Shares = ArrayLike<number>;
const { abs, atan2, floor, hypot, max, PI } = Math;

const point = union(number(), vector(2), vector(3));
export const maybe = <T>(kind: Kind<T>): Kind<T | undefined> => optional(kind);
export const place = {
  position: point, rotation: maybe(union(number(), vector(3))), scale: maybe(union(number(), vector(2), vector(3))),
  color: maybe(color()), opacity: maybe(number()),
};
export const named = { ...place, id: maybe(number()) };
export const spot = union(point, struct(place, "place")), spots = points(place, "place"), spotsShape = union(spots, array(spot)), placesShape = union(spots, array(struct(place, "place")));
const axis = union(vector(3), vector(2)), axes = { x: axis, y: axis, z: optional(vector(3)), origin: axis };
export const framesShape = points(axes, "transform");
export const whole = { position: vector(3), rotation: vector(3), scale: vector(3), color: color(), opacity: number() }, settled = points(whole);

const cells = {
  position: positionOf,
  rotation: (turn: number | Vector3 = 0): Vector3 => typeof turn === "number" ? [0, 0, turn] : turn,
  scale: (size: number | Numbers = 1): Vector3 => typeof size === "number" ? [size, size, size] : [size[0], size[1], size[2] ?? 1],
  color: (paint?: Color | null): Vector4 => paint ? boundedColor(paint) : [0, 0, 0, 0],
  opacity: (share = 1) => clamp(share),
};
type Cell = { cell(given?: unknown): number | Vector3 | Vector4 | null }["cell"];
const names = keysOf(cells);
export const eachName = <T>(make: (name: Name) => T) => Object.fromEntries(names.map(name => [name, make(name)])) as Record<Name, T>;
export const placeOf = ({ position, rotation, scale, color, opacity }: Omit<Place, "color"> & { readonly color?: Color | null }): Change =>
  ({ position: cells.position(position) ?? [0, 0, 0], rotation: cells.rotation(rotation), scale: cells.scale(scale), color: cells.color(color), opacity: cells.opacity(opacity) });

const widthOf = (type: Kind) => type.items ? type.length as number : 1;
function vectorsOf(places: Listed, name: Name, type: Kind) {
  const data = numbersOf(places, name), width = widthOf(type);
  return type.items ? Array.from({ length: places.length }, (_, i) => Array.from(data.subarray(width * i, width * (i + 1)))) : Array.from(data);
}

const tidied = eachName(() => new WeakMap<object, object>()), blanks: Partial<Record<Name, { readonly length: number; readonly column: object }>> = {}, blank = new WeakSet<object>();
function fits(name: Name, data: Shares) {
  const width = widthOf(whole[name]), last = name === "color" ? 3 : name === "opacity" ? 0 : -1;
  for (let i = 0; i < data.length; i++) {
    const n = data[i];
    if (n !== n || i % width === last && !(n >= 0 && n <= 1)) return false;
  }
  return true;
}
const laid = (name: Name, list: readonly unknown[]) => list.flatMap(x => (cells[name] as Cell)(Number.isNaN(Array.isArray(x) ? x[0] : x) ? undefined : x) ?? [NaN, NaN, NaN]);
const kept = (name: Name, length: number, data: Shares) => about(fromRecord(points({ [name]: whole[name] }), { length, [name]: data })).columns[name];
const made = (name: Name, list: readonly unknown[]) => kept(name, list.length, laid(name, list));
function blankOf(name: Name, length: number) {
  let last = blanks[name];
  if (last?.length !== length) {
    const cell = laid(name, [undefined]), data = new Float64Array(cell.length * length);
    if (cell.some(n => n)) for (let i = 0; i < data.length; i++) data[i] = cell[i % cell.length];
    blanks[name] = last = { length, column: kept(name, length, data) };
    blank.add(last.column);
  }
  return last.column;
}
export const has = (places: Settled, name: Name) => !blank.has(about(places).columns[name]);
function tidyColumn(places: Listed, name: Name) {
  const { length, points: { [name]: type }, columns: { [name]: own } } = about(places);
  if (!own || !type) return blankOf(name, length);
  const known = tidied[name].get(own) ?? (type.items?.type === whole[name].items?.type && type.length === whole[name].length && (isColumn(columnOf(places, name)) || fits(name, numbersOf(places, name)))
    ? own : made(name, vectorsOf(places, name, type)));
  tidied[name].set(own, known);
  return known;
}
type Held = Float64Array | Column;
const gaps = memo((data: Float64Array) => data.includes(NaN));
export const isHoled = (data: Held): data is Float64Array => !isColumn(data) && gaps(data);
const isGap = (position: Float64Array, i: number) => Number.isNaN(position[3 * i]);
export function changed<T extends Listed>(places: T, columns: Table<object>) {
  const { points: kinds, columns: own, length } = about(places as Listed);
  return fromRecord(points(kinds as Table<Kind>), { length, ...own, ...columns }) as unknown as T;
}
export function emptied(places: Settled) {
  const position = columnOf(places, "position");
  if (!isHoled(position)) return places;
  const columns = eachName(name => new Float64Array(numbersOf(places, name)));
  for (let i = 0; i < places.length; i++) if (isGap(position, i)) for (const name of names) {
    const width = widthOf(whole[name]);
    columns[name].fill(NaN, width * i, width * (i + 1));
  }
  const made = changed(places, columns);
  for (const name of names) if (!has(places, name)) blank.add(about(made).columns[name]);
  return made;
}
export const isTable = (value: object): value is Listed => "points" in (about(value) ?? {});
export const placesOf = memo((elements: Places) => {
  if (isTable(elements)) return emptied(changed(elements as Settled, eachName(name => tidyColumn(elements, name))));
  const listed = elements.map((element): { readonly [N in Name | "id" | "splat"]?: unknown } => element && typeof element === "object" && "position" in element ? element : { position: element });
  const ids = listed.some(item => item.id != null) ? { id: listed.map(item => item.id ?? NaN) } : {};
  const radii = listed.map(({ splat }) => Array.isArray(splat) && splat.length === 3 && splat.every(Number.isFinite) ? splat : null);
  const splats = radii.some(Boolean) ? { splat: radii.flatMap(row => row ?? [NaN, NaN, NaN]) } : {};
  return emptied(fromRecord(settled, { length: listed.length, ...ids, ...splats, ...eachName(name => listed.some(item => item[name] != null) ? laid(name, listed.map(item => item[name])) : blankOf(name, listed.length)) }));
});

const plainIn = (fields: Table<Kind>) => Object.fromEntries(Object.entries(fields).filter(([, { type }]) => type === "number" || type === "string" || type === "vector"));
export const plain = memo((places: Settled): Settled => {
  const { points: kinds, columns, length } = about(places as Listed), kept = plainIn(kinds as Table<Kind>), names = keysOf(kept);
  return names.length === Object.keys(kinds).length ? places : fromRecord(points(kept), { length, ...Object.fromEntries(names.map(name => [name, columns[name]])) }) as unknown as Settled;
});
export const kindsWithin = (kind?: Kind): readonly Kind[] => kindsOf(kind).flatMap(one => one.type === "array" ? kindsWithin(one.items) : [one]);
const fieldsOf = ({ type, items, fields }: Kind) => (type === "points" ? items?.fields : fields) ?? {};
export const isPlaced = (kind?: Kind) => kindsWithin(kind).some(one => fieldsOf(one).position);
export const likeThese = (...kinds: readonly (Kind | undefined)[]) =>
  points({ ...Object.assign({}, ...kinds.flatMap(kindsWithin).map(one => one.type === "points" && plainIn(fieldsOf(one)))) as object, ...whole }, "place");

export const isFrames = (elements: Places | Frames): elements is Frames => {
  if (isTable(elements)) return !!about(elements).points.origin;
  const first = (elements as readonly unknown[]).find(item => item !== null);
  return !!first && typeof first === "object" && "origin" in first;
};
export function eachFrame(frames: Frames, see: (i: number, frame: Float64Array) => void) {
  const frame = new Float64Array(12), { length } = frames;
  if (isTable(frames)) {
    const { points } = about(frames), columns = keysOf(axes).map(name => points[name] ? numbersOf(frames, name) : null);
    for (let i = 0; i < length; i++) {
      for (let k = 0; k < 4; k++) {
        const data = columns[k], wide = data ? data.length / length : 0;
        for (let n = 0; n < 3; n++) frame[3 * k + n] = data && n < wide ? data[wide * i + n] : !data && n === 2 ? 1 : 0;
      }
      if (!Number.isNaN(frame[9])) see(i, frame);
    }
  } else for (let i = 0; i < length; i++) {
    const one = frames[i];
    if (!one) continue;
    const { x, y, z, origin } = spaces.solid(one);
    for (let n = 0; n < 3; n++) frame[n] = x[n], frame[3 + n] = y[n], frame[6 + n] = z[n], frame[9 + n] = origin[n];
    see(i, frame);
  }
}
export const presentAt = memo((frames: Frames): readonly number[] => {
  const rows: number[] = [];
  eachFrame(frames, i => rows.push(i));
  return rows;
});
export const present = memo((frames: Frames): Frames => {
  if (!isTable(frames)) return frames.filter(frame => frame !== null);
  const rows = presentAt(frames);
  return rows.length === frames.length ? frames : rowsAt(frames, rows) as unknown as Framed;
});

export function rowsAt(table: Listed, rows: Numbers): Listed {
  const given = Object.entries(about(table).points).flatMap(([name, type]) => type && (type.type === "number" || type.items?.type === "number") ? [[name, type] as const] : []);
  return fromRecord(points(Object.fromEntries(given)), { length: rows.length, ...Object.fromEntries(given.map(([name, type]) => {
    const data = numbersOf(table, name), width = widthOf(type), made = new Float64Array(width * rows.length).fill(NaN);
    rows.forEach((row, i) => { for (let k = 0; row >= 0 && k < width; k++) made[width * i + k] = data[width * row + k]; });
    return [name, made];
  })) });
}
const tableOf = (elements: Places): Listed => isTable(elements) ? elements : placesOf(elements);
export const seatsOf = memo((elements: Places) => {
  const position = isHoled(columnOf(tableOf(elements), "position")) && columnOf(placesOf(elements), "position");
  return position && isHoled(position) ? [...Array(elements.length).keys()].filter(i => !isGap(position, i)) : null;
});
export const withoutGaps = memo((elements: Places) => {
  const seats = seatsOf(elements);
  return seats ? rowsAt(placesOf(elements), seats) : tableOf(elements);
});

function within(list: Shares, most: number) {
  for (let i = 0; i < list.length; i++) if (abs(list[i]) >= most) return false;
  return true;
}
export const reach = { position: 1e30, scale: 1e15 };
const checked = new WeakSet();
export function bounded<T extends { readonly position?: Shares; readonly scale?: Shares }>(columns: T) {
  for (const name of keysOf(reach)) {
    const own = columns[name];
    if (own && !within(own, reach[name])) throw "The numbers are too large";
  }
  return columns;
}
export function usable<T extends Listed>(places: T) {
  for (const name of keysOf(reach)) {
    const own = about(places as Listed).columns[name];
    if (!own || checked.has(own)) continue;
    const data = columnOf(places, name);
    if (!isColumn(data)) bounded({ [name]: data });
    checked.add(own);
  }
  return places;
}

const toward = (n: number, rest: number, share: number) => rest + (n - rest) * share;
const sized = (n: number, share: number) => n < 0 ? toward(n, 1, share) : max(0, toward(n, 1, share));
export const part = ({ position, rotation, scale, color: [r, g, b, a], opacity }: Change, share: number): Change => ({
  position: three(i => position[i] * share), rotation: three(i => rotation[i] * share), scale: three(i => sized(scale[i], share)),
  color: [r, g, b, a * clamp(share)], opacity: clamp(toward(opacity, 1, share)),
});

const still = ([a, b, c]: Vector3) => !a && !b && !c;
export function anglesOf(way: ArrayLike<number>, to: Rows, at: number) {
  const level = hypot(way[5], way[8]), free = level > upright;
  to[at] = (free ? atan2(way[5], way[8]) : atan2(-way[7], way[4])) * 180 / PI;
  to[at + 1] = atan2(-way[2], level) * 180 / PI;
  to[at + 2] = free ? atan2(way[1], way[0]) * 180 / PI : 0;
}
export function axesOf(turn: ArrayLike<number>, at: number, way: Rows) {
  const x = turn[at], y = turn[at + 1], z = turn[at + 2], w = turn[at + 3];
  way[0] = 1 - 2 * (y * y + z * z), way[1] = 2 * (x * y + w * z), way[2] = 2 * (x * z - w * y);
  way[3] = 2 * (x * y - w * z), way[4] = 1 - 2 * (x * x + z * z), way[5] = 2 * (y * z + w * x);
  way[6] = 2 * (x * z + w * y), way[7] = 2 * (y * z - w * x), way[8] = 1 - 2 * (x * x + y * y);
}

const way = new Float64Array(9), more = new Float64Array(9), both = new Float64Array(9);
function turn(own: Float64Array, at: number) {
  spaces.axes(own[at], own[at + 1], own[at + 2], way);
  for (let row = 0; row < 9; row += 3) for (let n = 0; n < 3; n++) both[row + n] = way[n] * more[row] + way[3 + n] * more[row + 1] + way[6 + n] * more[row + 2] + 0;
  anglesOf(both, own, at);
}

export type Colored = Change & { readonly colors?: readonly Vector4[] };
const changes: Record<Name, (own: Float64Array, by: Colored, shares: Shares, turns: Shares) => void> = {
  position(own, { position: [x, y, z] }, shares, turns) {
    let a = NaN, b = NaN, c = NaN;
    for (let i = 0, at = 0; i < shares.length; i++, at += 3) {
      const share = shares[i];
      if (!share) continue;
      if (turns[at] !== a || turns[at + 1] !== b || turns[at + 2] !== c) spaces.axes(a = turns[at], b = turns[at + 1], c = turns[at + 2], way);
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
      if (share !== last) spaces.axes(a * share, b * share, c * share, more), last = share;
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

export const most = 4_000_000;
export const acting = (by: Colored): Record<Name, boolean> => ({
  position: !still(by.position), rotation: !still(by.rotation), scale: by.scale.some(n => n !== 1), color: !!by.colors || by.color[3] > 0, opacity: by.opacity < 1,
});
const none = new Float64Array();
export function moved(places: Settled, by: Colored, shares: Shares) {
  const active = acting(by), columns: Partial<Record<Name, Float64Array>> = {}, turns = active.position ? numbersOf(places, "rotation") : none;
  for (const name of names) if (active[name]) changes[name](columns[name] = new Float64Array(numbersOf(places, name)), by, shares, turns);
  bounded(columns);
  const made = changed(places, columns);
  for (const name of keysOf(reach)) checked.add(about(made).columns[name]);
  return made;
}

export function drawnAt({ layers }: Drawing, { x, y, origin }: Transform<3>, [r, g, b, share]: Numbers | Float64Array, opacity: number): Layer[] {
  if (!opacity || x[0] * y[1] === x[1] * y[0]) return [];
  const mix = ([u, v, w, a]: Numbers): Vector4 => [u + (r - u) * share, v + (g - v) * share, w + (b - w) * share, a * opacity];
  const paint = (value: Paint): Paint => !share && opacity === 1 ? value : "stops" in value
    ? { ...value, stops: value.stops.map(([at, ...rest]): Stop => [at, ...mix(rest)]) } : mix(value);
  return mapped({ layers }, [x[0], x[1], y[0], y[1], origin[0], origin[1]]).layers.map(layer => {
    const { fill, stroke } = lookOf(layer);
    return { path: layer.path, ...(fill && { fill: paint(fill) }), ...(stroke && { stroke: { ...stroke, paint: paint(stroke.paint) } }) };
  });
}
