import { createPoints, readBuffer } from "@gemma/core";
import { place, placesOf, whole } from "./places.js";

const { abs, max, min, sqrt } = Math;
const most = 4_000_000, row = 8;
export const breadth = 0.05;

export function onlyDots(places) {
  const pick = columns => Object.fromEntries(Object.keys(place).filter(name => columns[name]).map(name => [name, columns[name]]));
  return createPoints(pick(places.points), pick(places.columns), places.length);
}

function readerOf(elements) {
  const { points } = elements;
  if (points && ["position", "scale", "color", "opacity"].every(name => !points[name] || points[name].length === whole[name].length && points[name] !== "any"))
    return name => points[name] ? readBuffer(elements, name) : null;
  const places = placesOf(elements);
  return name => readBuffer(places, name);
}

function placed(spots, position, wide) {
  let [a, b, c, d, e, f] = [Infinity, -Infinity, Infinity, -Infinity, Infinity, -Infinity], widest = 0, least = Infinity;
  for (let i = 0, k = 0, at = 0; k < position.length; i++, k += 3, at += row) {
    const x = position[k], y = position[k + 1], z = position[k + 2], width = wide[i];
    if (!(width > 0) || x + y + z !== x + y + z) continue;
    spots[at] = x, spots[at + 1] = y, spots[at + 2] = z, spots[at + 3] = width;
    if (x < a) a = x;
    if (x > b) b = x;
    if (y < c) c = y;
    if (y > d) d = y;
    if (z < e) e = z;
    if (z > f) f = z;
    if (width > widest) widest = width;
    if (width < least) least = width;
  }
  return { least, box: widest ? [[a, b], [c, d], [e, f]].map(([low, high]) => [low - widest / 2, high + widest / 2]) : null };
}

function widthsOf(scale, count) {
  const wide = new Float64Array(count).fill(breadth);
  if (scale) for (let i = 0, k = 0; i < count; i++, k += 3) {
    const share = sqrt(abs(scale[k] * scale[k + 1]));
    if (share === share) wide[i] *= share;
  }
  return wide;
}

function made(elements) {
  const { length: count } = elements, read = readerOf(elements);
  if (count > most) throw `At most ${most.toLocaleString("en")} dots work.`;
  const spots = new Float32Array(new SharedArrayBuffer(4 * row * max(1, count))).fill(1), color = read("color"), opacity = read("opacity");
  let faint = false, clear = !!opacity;
  if (color) for (let k = 0, at = 4; k < color.length; k += 4, at += row) {
    const over = color[k + 3];
    if (!(over > 0)) continue;
    const share = min(1, over);
    spots[at] = 1 + (color[k] - 1) * share, spots[at + 1] = 1 + (color[k + 1] - 1) * share, spots[at + 2] = 1 + (color[k + 2] - 1) * share;
  }
  if (opacity) for (let i = 0, at = 7; i < count; i++, at += row) {
    const share = opacity[i];
    if (share < 1) spots[at] = max(0, share), faint = true;
    else clear = false;
  }
  return { spots, count, faint, clear, ...placed(spots, read("position"), widthsOf(read("scale"), count)) };
}

const known = new WeakMap();
export function dotsOf(elements) {
  if (!known.has(elements)) known.set(elements, made(elements));
  return known.get(elements);
}
