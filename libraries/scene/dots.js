import { createPoints } from "@gemma/core";
import { columnOf } from "@gemma/graphics/pass.js";
import { place, placesOf, whole } from "./places.js";
import { boxAround } from "./moved.js";
import { boundsOf, once, sixOf } from "./surface.js";

const { abs, max, min, sqrt } = Math;
const most = 4_000_000;
export const breadth = 0.05;

export function onlyDots(places) {
  const pick = columns => Object.fromEntries(Object.keys(place).filter(name => columns[name]).map(name => [name, columns[name]]));
  return createPoints(pick(places.points), pick(places.columns), places.length, places);
}

const alike = (a, b) => a === b || a !== "any" && a.items === b.items && a.length === b.length && !!a.items;
function columnIn(elements, name) {
  const type = elements.points?.[name];
  if (elements.points && (!type || alike(type, whole[name]))) return type ? columnOf(elements, name) : null;
  return columnOf(placesOf(elements), name);
}

const room = count => new Float32Array(new SharedArrayBuffer(4 * count));
const pointsOf = once(position => {
  if (position.desk) return { points: position, get box() { return sixOf(boxAround(position).read()); } };
  const points = room(position.length);
  points.set(position);
  return { points, box: boundsOf(points) };
});

const sizesOf = once(scale => {
  const sizes = room(scale.length / 3);
  let least = Infinity, widest = 0;
  for (let i = 0, k = 0; i < sizes.length; i++, k += 3) {
    const size = sqrt(abs(scale[k] * scale[k + 1]));
    sizes[i] = size === size ? size : 1;
    if (sizes[i] > widest) widest = sizes[i];
    if (sizes[i] > 0 && sizes[i] < least) least = sizes[i];
  }
  return { sizes, least, widest };
});

function paintsOf(color, opacity, count) {
  if (!color && !opacity) return { paints: null, faint: false, clear: false };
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

export const dotsOf = once(elements => {
  const { length: count } = elements;
  if (count > most) throw `At most ${most.toLocaleString("en")} dots work.`;
  const [position, scale, color, opacity] = ["position", "scale", "color", "opacity"].map(name => columnIn(elements, name));
  const spots = pointsOf(position), { sizes = null, least = 1, widest = 1 } = scale ? sizesOf(scale) : {}, { paints, faint, clear } = paintIn(color, opacity, count);
  const box = widest ? elements.box ?? spots.box : null, half = breadth * widest / 2;
  return {
    count, faint, clear, least: breadth * least, columns: { position: spots.points, normal: null, uv: null, face: sizes, color: paints },
    box: box?.every(([low]) => low < Infinity) ? box.map(([low, high]) => [low - half, high + half]) : null,
  };
});
