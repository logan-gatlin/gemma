import type { Bounds, Kind, Points, Table, Vector2 } from "@gemma/core";
import { atMost, memo, number, points, vector } from "@gemma/core/internal.ts";
import { about, floats, fromRecord, isColumn, ranged, type Column, type Data } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { isTable, most, named, place, placesOf, rowsAt, whole, type Listed, type Name, type Place, type Places } from "./places.ts";
import { boxAround, rangeIn } from "./moved.ts";
import { boundsOf, sixOf } from "./surface.ts";
import { paintsOnCard, pointsOnCard, sizesOnCard, splatsOnCard } from "./on-card.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { Recipe, type Laid } from "./laid.ts";

export { floats };
export type Dots = Points<Place>;
export type Held = Float64Array | Column;
export interface About { readonly least?: number; readonly widest?: number; readonly spans?: readonly Vector2[]; readonly faint?: boolean; readonly clear?: boolean; readonly box?: Bounds | null; readonly loose?: number }
interface Painted { readonly paints: Data | null; readonly faint: boolean; readonly clear: boolean }
interface Sized { readonly sizes: Data; readonly least: number; readonly widest: number }
const { abs, max, min, sqrt } = Math;
export const breadth = 5;

function only(kept: Table<Kind>, places: Listed) {
  const { points: kinds, columns, length } = about(places);
  if (radiiOf(kinds.splat)) kept = { ...kept, splat: kinds.splat };
  if (Object.keys(kinds).every(name => kept[name])) return places as Dots;
  return fromRecord(points(kept), { length, ...Object.fromEntries(Object.keys(kept).filter(name => columns[name]).map(name => [name, columns[name]])) }) as unknown as Dots;
}
export const onlyDots = (places: Listed) => only(place, places);
export const orientedDots = (places: Listed) => only({ position: whole.position, rotation: whole.rotation }, places);
export const namedDots = (places: Listed) => only(about(places).points.id?.type === "number" ? named : place, places);

export const enough = (count: number, things: string) => atMost(count, most, things);

const alike = (a: Kind, b: Kind) => a.type === b.type && a.length === b.length && a.items?.type === b.items?.type;
export function columnIn(elements: Places, name: Name): Held | null {
  if (!isTable(elements)) return columnOf(placesOf(elements), name);
  const type = about(elements).points[name];
  return !type ? null : columnOf(alike(type, whole[name]) || name === "scale" && type.type === "number" ? elements : placesOf(elements), name);
}

const room = (count: number) => new Float32Array(new SharedArrayBuffer(4 * count));
const known = new WeakMap<Data, About>();
export const told = <T extends Data>(column: T, about: About) => (known.set(column, about), column), toldOf = (column: Data) => known.get(column), looseness = (column: Held | null) => isColumn(column) && toldOf(column)?.loose || 0;

const spanOf = memo((position: Held) => isColumn(position) ? { get box() { return toldOf(position)?.box ?? sixOf(boxAround(position).read()); } } : { box: boundsOf(floats(position) as Float32Array) });
const positionIn = (elements: Places) => columnIn(elements, "position") as Held;
export const middlesOf = (elements: Places, position = positionIn(elements)) => spanOf(position).box;
export function snugOf(elements: Places) {
  const position = positionIn(elements);
  return isColumn(position) && looseness(position) ? sixOf(boxAround(position).read()) : middlesOf(elements, position);
}

const sizes = new WeakMap<Held, Sized>();
function sizesOf(scale: Held, wide: number) {
  let made = sizes.get(scale);
  if (!made) sizes.set(scale, made = isColumn(scale) ? { sizes: wide === 1 ? scale : sizesOnCard(scale), least: 0, widest: 1, ...toldOf(scale) } : sized(scale, wide));
  return made;
}
function sized(scale: Float64Array, wide: number): Sized {
  const sizes = room(scale.length / wide);
  let least = Infinity, widest = 0;
  for (let i = 0, k = 0; i < sizes.length; i++, k += wide) {
    const size = wide === 1 ? abs(scale[k]) : sqrt(abs(scale[k] * scale[k + 1]));
    sizes[i] = size === size ? size : 1;
    if (sizes[i] > widest) widest = sizes[i];
    if (sizes[i] > 0 && sizes[i] < least) least = sizes[i];
  }
  return { sizes, least, widest };
}

const showing = memo((opacity: Held | Data) => isColumn(opacity) ? { faint: true, clear: false, ...toldOf(opacity) } : { faint: opacity.some(n => n < 1), clear: opacity.every(n => n < 1) });
export const fading = (opacity: Held | Data | null) => opacity ? showing(opacity) : { faint: false, clear: false };

function paintsOf(color: Held | null, opacity: Held | null, count: number): Painted {
  if (!color && !opacity) return { paints: null, faint: false, clear: false };
  if (isColumn(color) || isColumn(opacity))
    return { paints: paintsOnCard(color && floats(color), opacity && floats(opacity), count), ...fading(opacity) };
  const paints = room(4 * count).fill(1);
  let faint = false, clear = !!opacity;
  if (color) for (let at = 0; at < color.length; at += 4) {
    const over = color[at + 3];
    if (!(over > 0)) continue;
    const share = min(1, over);
    paints[at] = 1 + (color[at] - 1) * share, paints[at + 1] = 1 + (color[at + 1] - 1) * share, paints[at + 2] = 1 + (color[at + 2] - 1) * share;
  }
  if (opacity) for (let i = 0, at = 3; i < count; i++, at += 4) {
    const share = opacity[i];
    if (share < 1) paints[at] = max(0, share), faint = true;
    else clear = false;
  }
  return { paints, faint, clear };
}

const painted = new WeakMap<Held, Painted & { readonly opacity: Held | null }>();
function paintIn(color: Held | null, opacity: Held | null, count: number) {
  const key = color ?? opacity, last = key && painted.get(key);
  if (last?.opacity === opacity) return last;
  const made = { opacity, ...paintsOf(color, opacity, count) };
  if (key) painted.set(key, made);
  return made;
}

export type Table3D = ReturnType<typeof tableOf>;
export const tableOf = memo((elements: Places) => {
  const { length: count } = elements;
  enough(count, "dots");
  const position = positionIn(elements), scale = columnIn(elements, "scale"), color = columnIn(elements, "color"), opacity = columnIn(elements, "opacity");
  const look = scale ? sizesOf(scale, scale.length / count) : { sizes: null, least: 1, widest: 1 }, { paints, faint, clear } = paintIn(color, opacity, count);
  return { count, position: floats(position), ...look, paints, faint, clear, get box() { return middlesOf(elements, position); } };
});

export const padded = (box: Bounds | null, half: number): Bounds | null => half > 0 && box?.every(([low]) => low < Infinity) ? three(i => [box[i][0] - half, box[i][1] + half]) : null;

export function snugDots(elements: Places, thick: number) {
  const { sizes, widest } = tableOf(elements), most = isColumn(sizes) ? rangeIn(sizes).read()[3] : widest;
  return padded(snugOf(elements), thick * most / 2);
}

const radiiOf = (kind?: Kind) => kind?.type === "vector" && kind.length === 3 && kind.items?.type === "number";
export const repeated = new WeakMap<Listed, Recipe<Listed>>();
export const hasSplats = (elements: object) => isTable(elements) && radiiOf(about(elements).points.splat);

const separate = memo((table: Listed) => {
  const radii = columnOf(table, "splat"), data = isColumn(radii) ? radii.read() : radii;
  if (!data.includes(NaN)) return [table];
  const plain: number[] = [], soft: number[] = [];
  for (let i = 0; i < table.length; i++) (Number.isNaN(data[3 * i]) ? plain : soft).push(i);
  const { length, columns: { splat, ...columns } } = about(rowsAt(table, plain));
  const dots = fromRecord(points(place), { length, ...columns });
  return soft.length ? [dots, rowsAt(table, soft)] : [dots];
});

export const divided = memo((table: Listed): readonly Listed[] => {
  if (!hasSplats(table)) return [table];
  const recipe = repeated.get(table), parts = separate(recipe?.base ?? table);
  if (!recipe || parts.length === 1 && hasSplats(parts[0])) return recipe ? [table] : parts;
  return parts.map(part => copiedTable(part, recipe));
});

function splatsOf(elements: Places) {
  if (!isTable(elements) || !hasSplats(elements)) return;
  const recipe = repeated.get(elements), base = recipe?.base ?? elements;
  const radii = floats(columnOf(base, "splat")), rotation = columnIn(base, "rotation"), scale = columnIn(base, "scale");
  return { radii, rotation: rotation && floats(rotation), scale: scale && floats(scale), spots: recipe?.laid.drawn.spots };
}

function splatBounds(positions: Data, radii: Data, scale: Data | null) {
  const p = isColumn(positions) ? positions.read() : positions, r = isColumn(radii) ? radii.read() : radii, s = scale && (isColumn(scale) ? scale.read() : scale);
  const box = three((): [number, number] => [Infinity, -Infinity]), scalar = s && s.length * 3 === r.length;
  for (let i = 0; i < r.length; i += 3) {
    let size = 0;
    for (let k = i; k < i + 3; k++) {
      const n = s ? s[scalar ? i / 3 : k] : 1;
      size = max(size, abs(r[k] * (n === n ? n : 1)));
    }
    if (!(size >= 0)) size = breadth / 6;
    for (let k = 0; k < 3; k++) {
      const value = p[i + k];
      if (value - 3 * size < box[k][0]) box[k][0] = value - 3 * size;
      if (value + 3 * size > box[k][1]) box[k][1] = value + 3 * size;
    }
  }
  return box;
}

export const dotsOf = memo((elements: Places) => {
  const recipe = isTable(elements) ? repeated.get(elements) : undefined;
  const base = recipe?.base ?? elements, { position, sizes, paints, faint, clear, least, widest } = tableOf(base), thickness = breadth * widest;
  const splats = splatsOf(elements);
  const box = splats ? splatBounds(position, splats.radii, splats.scale) : thickness ? padded(tableOf(base).box, thickness / 2) : null;
  return {
    count: elements.length, thickness: splats ? 0 : thickness, splats, faint, clear, least: breadth * least, columns: { position, normal: null, uv: null, face: sizes, color: paints },
    box: recipe ? recipe.laid.span(box) : box,
  };
});

export function copiedTable(table: Listed, recipe: Recipe<Listed>) {
  const copies = copiedDots(table, recipe.laid, recipe.count);
  if (copies.length && hasSplats(table)) repeated.set(copies, table === recipe.base ? recipe : new Recipe(table, recipe.each, recipe.count, () => recipe.laid, recipe.places, recipe.onCard));
  return copies;
}

const looks = points({ position: vector(3), scale: number(), color: vector(4), opacity: number() }), nothing = { position: [], scale: [], color: [], opacity: [] };
export function dressed(columns: Readonly<Record<keyof typeof nothing, object>> = nothing, count = 0): Dots {
  if (isColumn(columns.color)) ranged(columns.color);
  return fromRecord(looks, { length: count, ...columns });
}
export function copiedDots(elements: Places, laid: Laid, count: number) {
  if (!elements.length || !count) return dressed();
  const table = tableOf(elements), { drawn: { spots, faint, clear }, sizes: { least, widest } } = laid, made = pointsOnCard(table, spots, count * elements.length);
  told(made.position, { box: laid.span(table.box), loose: Number(laid.onCard || looseness(positionIn(elements)) > 0) });
  told(made.scale, { least: least * table.least, widest: widest * table.widest });
  told(made.opacity, { faint: faint || table.faint, clear: clear || table.clear });
  const splats = splatsOf(elements);
  return dressed(splats ? { ...made, ...splatsOnCard(splats, spots, made.scale) } : made, count * elements.length);
}
