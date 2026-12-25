import { atMost, createPoints, number, vector } from "@gemma/core";
import { memo } from "@gemma/graphics/drawing.js";
import { columnOf } from "@gemma/graphics/pass.js";
import { place, placesOf, whole } from "./places.js";
import { boxAround } from "./moved.js";
import { boundsOf, sixOf } from "./surface.js";
import { paintsOnCard, pointsOnCard, sizesOnCard } from "./on-card.js";
import { row, spanOf as spanning } from "./recipe.js";

const { abs, hypot, max, min, sqrt } = Math;
const most = 4_000_000;
export const breadth = 5;

export function onlyDots(places) {
  if (Object.keys(places.points).every(name => place[name])) return places;
  const pick = columns => Object.fromEntries(Object.keys(place).filter(name => columns[name]).map(name => [name, columns[name]]));
  return createPoints(pick(places.points), pick(places.columns), places.length, places);
}

export const enough = (count, things) => atMost(count, most, things);

const alike = (a, b) => a === b || a !== "any" && a.items === b.items && a.length === b.length && !!a.items;
function columnIn(elements, name) {
  const type = elements.points?.[name];
  if (elements.points && (!type || alike(type, whole[name]) || name === "scale" && type === "number")) return type ? columnOf(elements, name) : null;
  return columnOf(placesOf(elements), name);
}

const room = count => new Float32Array(new SharedArrayBuffer(4 * count));
export const floats = memo(column => {
  if (column.desk) return column;
  const copy = room(column.length);
  copy.set(column);
  return copy;
});
const spanOf = memo(position => position.desk ? { get box() { return sixOf(boxAround(position).read()); } } : { box: boundsOf(floats(position)) });

const known = new WeakMap();
export const told = (column, about) => (known.set(column, about), column);

const sizes = new WeakMap();
function sizesOf(scale, wide) {
  if (!sizes.has(scale)) sizes.set(scale, scale.desk ? { sizes: wide === 1 ? scale : sizesOnCard(scale), least: 0, widest: 1, ...known.get(scale) } : sized(scale, wide));
  return sizes.get(scale);
}
function sized(scale, wide) {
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

function paintsOf(color, opacity, count) {
  if (!color && !opacity) return { paints: null, faint: false, clear: false };
  if (color?.desk || opacity?.desk)
    return { paints: paintsOnCard(color && floats(color), opacity && floats(opacity), count), faint: !!opacity, clear: false, ...known.get(opacity) };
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

const painted = new WeakMap();
function paintIn(color, opacity, count) {
  const last = painted.get(color ?? opacity ?? {});
  if (last?.opacity === opacity) return last;
  const made = { opacity, ...paintsOf(color, opacity, count) };
  if (color ?? opacity) painted.set(color ?? opacity, made);
  return made;
}

export const tableOf = memo(elements => {
  const { length: count } = elements;
  enough(count, "dots");
  const [position, scale, color, opacity] = ["position", "scale", "color", "opacity"].map(name => columnIn(elements, name));
  const look = scale ? sizesOf(scale, scale.length / count) : { sizes: null, least: 1, widest: 1 }, { paints, faint, clear } = paintIn(color, opacity, count);
  return { count, position: floats(position), ...look, paints, faint, clear, get box() { return elements.box ?? spanOf(position).box; } };
});

export const padded = (box, half) => half > 0 && box?.every(([low]) => low < Infinity) ? box.map(([low, high]) => [low - half, high + half]) : null;

export const dotsOf = memo(elements => {
  const { count, position, sizes, paints, faint, clear, least, widest } = tableOf(elements), thickness = breadth * widest;
  return {
    count, thickness, faint: faint || !least, clear, least: breadth * least, columns: { position, normal: null, uv: null, face: sizes, color: paints },
    box: thickness ? padded(tableOf(elements).box, thickness / 2) : null,
  };
});

const spreadOf = (rows, at) => {
  const [a, b, c, , d, e, f] = rows.subarray(at, at + 7);
  return sqrt(hypot(b * f - c * e, c * d - a * f, a * e - b * d));
};
const looks = { position: vector(3), scale: number(), color: vector(4), opacity: number() }, nothing = Object.fromEntries(Object.keys(looks).map(name => [name, []]));
export const dressed = (columns = nothing, count = 0, options) => createPoints(looks, columns, count, options);
export function copiedDots(elements, { spots, faint, clear }, rows, count) {
  if (!elements.length || !count) return dressed();
  const table = tableOf(elements), made = pointsOnCard(table, spots, count * elements.length);
  let [least, widest] = [Infinity, 0];
  for (let at = 0; at < rows.length; at += row) {
    const size = spreadOf(rows, at);
    least = min(least, size), widest = max(widest, size);
  }
  told(made.scale, { least: least * table.least, widest: widest * table.widest });
  told(made.opacity, { faint: faint || table.faint, clear: clear || table.clear });
  return dressed(made, count * elements.length, { box: spanning(table.box, rows) });
}
