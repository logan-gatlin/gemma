import { number, points, vector, type Bounds, type Kind, type Points, type Table, type Vector2 } from "@gemma/core";
import { atMost, memo } from "@gemma/core/internal.ts";
import { about, floats, fromRecord, isColumn, ranged, type Column, type Data } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { isTable, most, named, place, placesOf, whole, type Listed, type Name, type Place, type Places } from "./places.ts";
import { boxAround, rangeIn } from "./moved.ts";
import { boundsOf, sixOf } from "./surface.ts";
import { paintsOnCard, pointsOnCard, sizesOnCard } from "./on-card.ts";
import { three } from "@gemma/graphics/matrices.ts";
import type { Laid } from "./laid.ts";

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
  if (Object.keys(kinds).every(name => kept[name])) return places as Dots;
  return fromRecord(points(kept), { length, ...Object.fromEntries(Object.keys(kept).filter(name => columns[name]).map(name => [name, columns[name]])) }) as unknown as Dots;
}
export const onlyDots = (places: Listed) => only(place, places);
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

const showing = memo((opacity: Held) => isColumn(opacity) ? { faint: true, clear: false, ...toldOf(opacity) } : { faint: opacity.some(n => n < 1), clear: opacity.every(n => n < 1) });
export const fading = (opacity: Held | null) => opacity ? showing(opacity) : { faint: false, clear: false };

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

export const dotsOf = memo((elements: Places) => {
  const { count, position, sizes, paints, faint, clear, least, widest } = tableOf(elements), thickness = breadth * widest;
  return {
    count, thickness, faint, clear, least: breadth * least, columns: { position, normal: null, uv: null, face: sizes, color: paints },
    box: thickness ? padded(tableOf(elements).box, thickness / 2) : null,
  };
});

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
  return dressed(made, count * elements.length);
}
