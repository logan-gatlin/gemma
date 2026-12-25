import { array, choice, number, optional, struct, union, vector } from "@gemma/core";
import { bounds as pathBounds, path, transform as moved } from "./knots.js";
import { dash, outline } from "./stroke.js";

const { abs, hypot, max, min, round, sqrt } = Math;
export const caps = ["Flat", "Round", "Square"], joins = ["Sharp", "Round", "Cut"];
const paint = union(vector(4), struct({
  gradient: choice("Linear", "Radial"), from: vector(2), to: vector(2), stops: array(vector(5)),
}, "gradient"));
const type = struct({
  layers: array(struct({
    path: union(array(struct({ path: path(), at: vector(6) })), path()),
    fill: optional(paint),
    stroke: optional(struct({
      paint, width: number(), offset: number(), dash: array(number()),
      cap: choice(...caps), join: choice(...joins),
    })),
  })),
}, "drawing");
export const drawing = () => type;

export const memo = build => {
  const known = new WeakMap();
  return key => {
    if (!known.has(key)) known.set(key, build(key));
    return known.get(key);
  };
};

const { isFrozen } = Object, sure = new WeakSet(), spots = [0, 1, 2, 3, 4, 5];
const held = (value, keys) => isFrozen(value) && keys.every(key => Object.getOwnPropertyDescriptor(value, key)?.writable === false);
const lasting = contour => sure.has(contour) || held(contour, ["closed", "knots"]) && held(contour.knots, contour.knots.keys()) &&
  contour.knots.every(knot => held(knot, spots)) && !!sure.add(contour);
const lasts = path => sure.has(path) || held(path, ["contours"]) && held(path.contours, path.contours.keys()) && path.contours.every(lasting) && !!sure.add(path);
export const once = build => {
  const known = memo(build);
  return contour => lasting(contour) ? known(contour) : build(contour);
};

export function colorAt(stops, at) {
  const next = stops.findIndex(stop => stop[0] > at);
  if (next === 0) return stops[0].slice(1);
  if (next < 0) return stops.at(-1)?.slice(1) ?? [0, 0, 0, 0];
  const a = stops[next - 1], b = stops[next], t = (at - a[0]) / (b[0] - a[0]);
  const alpha = a[4] + (b[4] - a[4]) * t;
  if (!alpha) return [0, 0, 0, 0];
  return [...[1, 2, 3].map(i => (a[i] * a[4] * (1 - t) + b[i] * b[4] * t) / alpha), alpha];
}

function repaint(paint, matrix) {
  if (Array.isArray(paint)) return paint;
  const [a, b, c, d, e, f] = matrix;
  const at = ([x, y]) => [a * x + c * y + e, b * x + d * y + f];
  const from = at(paint.from), [ux, uy] = [paint.to[0] - paint.from[0], paint.to[1] - paint.from[1]];
  if (paint.gradient === "Radial") {
    const scale = sqrt(abs(a * d - b * c)), length = hypot(a * ux + c * uy, b * ux + d * uy);
    const reach = length ? scale * hypot(ux, uy) / length : 0;
    return { ...paint, from, to: [from[0] + (a * ux + c * uy) * reach, from[1] + (b * ux + d * uy) * reach] };
  }
  const [px, py] = [-a * uy + c * ux, -b * uy + d * ux], size = px * px + py * py;
  const [x, y] = [a * ux + c * uy, b * ux + d * uy], along = size ? (x * px + y * py) / size : 0;
  return { ...paint, from, to: [from[0] + x - along * px, from[1] + y - along * py] };
}

export const chain = ([a, b, c, d, e, f], [g, h, i, j, k, l]) =>
  [a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f];
export const still = [1, 0, 0, 1, 0, 0];
export const partsOf = path => path.contours ? [{ path, at: still }] : path;
export function frozen(value) {
  if (value === null || typeof value !== "object" || isFrozen(value)) return value;
  Object.values(value).forEach(frozen);
  return Object.freeze(value);
}
const places = memo(() => []);
function placed({ path, at }) {
  const known = isFrozen(path) ? places(path) : [], last = known.find(place => at.every((n, i) => n === place.at[i]));
  if (!last && known.unshift({ at: [...at], sights: 1, contours: null }) > 3) known.pop();
  if (last?.contours) return last.contours;
  const { contours } = moved(path, at);
  return last && ++last.sights > 2 && lasts(path) ? last.contours = frozen(contours) : contours;
}
export const gathered = path => path.contours ? path : { contours: path.flatMap(placed) };
export const joined = path => path.contours ? path : { contours: path.flatMap(({ path, at }) => moved(path, at).contours) };

export function transform(value, matrix) {
  if (value.contours) return moved(value, matrix);
  if (matrix.every((n, i) => n === still[i])) return value;
  const scale = sqrt(abs(matrix[0] * matrix[3] - matrix[1] * matrix[2]));
  return {
    layers: value.layers.map(({ path, fill, stroke }) => ({
      path: partsOf(path).map(({ path, at }) => ({ path, at: chain(matrix, at) })),
      ...(fill && { fill: repaint(fill, matrix) }),
      ...(stroke && { stroke: {
        ...stroke, paint: repaint(stroke.paint, matrix),
        width: stroke.width * scale, offset: stroke.offset * scale, dash: stroke.dash.map(n => n * scale),
      } }),
    })),
  };
}

const reach = { Flat: 0, Round: 1, Square: Math.SQRT2 };

export function bounds(value) {
  if (value.contours) return pathBounds(value);
  return value.layers.flatMap(({ path: given, fill, stroke }) => {
    const path = joined(given), box = pathBounds(path);
    if (!box) return [];
    const shut = path.contours.filter(contour => contour.closed);
    const area = fill && (shut.length === path.contours.length ? box : pathBounds({ contours: shut }));
    if (!(stroke?.width > 0)) return [area];
    const { width, cap, dash } = stroke, ends = dash.length ? width / 2 * reach[cap] : 0;
    const fine = 1e-5 * (max(box[2] - box[0], box[3] - box[1]) + width);
    return [area, pathBounds(outline(path, stroke, fine)), ends && [box[0] - ends, box[1] - ends, box[2] + ends, box[3] + ends]];
  }).filter(Boolean).reduce((all, box) => all
    ? [min(all[0], box[0]), min(all[1], box[1]), max(all[2], box[2]), max(all[3], box[3])] : box, null);
}

export const boxOf = memo(value => bounds(value) ?? [0, 0, 0, 0]);

const texts = once(() => []);
export const data = ({ contours }, digits = 2) => contours.map(contour => texts(contour)[digits] ??= written(contour, digits)).join("");

function written({ closed, knots }, digits) {
  if (!knots.length) return "";
  const unit = 10 ** digits, n = value => round(value * unit) / unit || 0;
  let text = `M${n(knots[0][0])} ${n(knots[0][1])}`;
  for (let i = 1; i < knots.length + (closed ? 1 : 0); i++) {
    const a = knots[i - 1], b = knots[i % knots.length];
    if (a[4] || a[5] || b[2] || b[3]) text += `C${n(a[0] + a[4])} ${n(a[1] + a[5])} ${n(b[0] + b[2])} ${n(b[1] + b[3])} ${n(b[0])} ${n(b[1])}`;
    else if (i < knots.length) text += `L${n(b[0])} ${n(b[1])}`;
  }
  return text + (closed ? "Z" : knots.length > 1 ? "" : "h0");
}

function numbersOf({ contours }) {
  const parts = [];
  let count = 1;
  for (const { closed, knots } of contours) {
    const { length } = knots;
    parts.push([closed, knots, length]), count += 2 + 6 * length;
  }
  const numbers = new Float64Array(count);
  let at = 0;
  numbers[at++] = parts.length;
  for (const [closed, knots, length] of parts) {
    numbers[at++] = closed ? 1 : 0, numbers[at++] = length;
    for (let i = 0; i < length; i++) {
      const knot = knots[i];
      for (let k = 0; k < 6; k++) {
        const value = knot[k];
        if (typeof value !== "number") return null;
        numbers[at++] = value;
      }
    }
  }
  return numbers;
}

function pathOf(numbers) {
  let at = 1;
  return { contours: Array.from({ length: numbers[0] }, () => {
    const closed = numbers[at++] === 1, count = numbers[at++];
    return { closed, knots: Array.from({ length: count }, () => Array.from(numbers.subarray(at, at += 6))) };
  }) };
}

const known = [], seen = new Set(), fixed = new WeakMap();
const most = { paths: 32, results: 6, size: 1.6e7, marks: 256 };

const markOf = ({ contours }) => contours.reduce((sum, { knots: [knot] }) =>
  knot ? (31 * sum + knot[0] + 7 * knot[1]) % 1e9 : sum, contours.length);

function again(mark) {
  const met = seen.delete(mark);
  seen.add(mark);
  if (seen.size > most.marks) seen.delete(seen.values().next().value);
  return met;
}

function trim() {
  let count = 0, size = 0;
  for (const { bytes, results } of known) {
    size += bytes.length;
    for (const result of results.values()) if (typeof result === "string") size += result.length;
    if (count && size > most.size || count === most.paths) break;
    count++;
  }
  known.length = count;
}

export function recall(path) {
  let numbers = fixed.get(path);
  if (!numbers && again(markOf(path))) {
    numbers = numbersOf(path);
    if (numbers && lasts(path)) fixed.set(path, numbers);
  }
  if (!numbers) return (key, make) => make(path);
  const bytes = Buffer.from(numbers.buffer), at = known.findIndex(entry => entry.bytes.equals(bytes));
  const entry = at < 0 ? { bytes, results: new Map() } : known.splice(at, 1)[0], { results } = entry;
  let copy;
  known.unshift(entry), trim();
  return (key, make) => {
    const result = results.has(key) ? results.get(key) : make(copy ??= pathOf(numbers));
    results.delete(key), results.set(key, result);
    if (results.size > most.results) results.delete(results.keys().next().value);
    trim();
    return result;
  };
}

const svg = { Flat: "butt", Round: "round", Square: "square", Sharp: "miter", Cut: "bevel" };
const channel = n => round(255 * max(0, min(1, n)));
const color = paint => `rgb(${channel(paint[0])},${channel(paint[1])},${channel(paint[2])})`;

export function markup({ layers }, { width, height, scale = 1, center = [0, 0], id = "g" }) {
  const digits = max(0, min(6, Math.ceil(Math.log10(scale)) + 2)), defs = [];
  const use = (paint, name) => {
    if (Array.isArray(paint)) return `${name}="${color(paint)}" ${name}-opacity="${paint[3]}"`;
    const key = `${id}${defs.length}`, [x1, y1] = paint.from, [x2, y2] = paint.to;
    const stops = paint.stops.flatMap((stop, i) => {
      const next = paint.stops[i + 1], fades = next && stop[4] !== next[4] && [1, 2, 3].some(c => stop[c] !== next[c]);
      const n = fades && next[0] > stop[0] ? 12 : 1;
      return Array.from({ length: n }, (_, k) => {
        const at = stop[0] + k / n * (n > 1 ? next[0] - stop[0] : 0);
        return [at, ...(k ? colorAt(paint.stops, at) : fades && !stop[4] ? [...next.slice(1, 4), 0] : stop.slice(1))];
      });
    }).map(([at, ...c]) => `<stop offset="${at}" stop-color="${color(c)}" stop-opacity="${c[3]}"/>`).join("");
    const kind = paint.gradient.toLowerCase(), r = hypot(x2 - x1, y2 - y1);
    defs.push(`<${kind}Gradient id="${key}" gradientUnits="userSpaceOnUse" ${kind === "radial"
      ? `cx="${x1}" cy="${y1}" r="${r}"` : `x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"`}>${stops}</${kind}Gradient>`);
    return `${name}="url(#${key})"`;
  };
  const shapes = layers.map(({ path, fill, stroke }) => {
    const { width, cap, join, offset } = stroke ?? {}, whole = gathered(path);
    const area = ({ contours }) => {
      const closed = { contours: contours.filter(contour => contour.closed) };
      return closed.contours.length ? data(closed, digits) : null;
    };
    const steady = whole.contours.every(lasting), look = steady && !(width > 0) ? null : recall(whole);
    let text = "";
    const inside = !fill ? null : steady ? area(whole) : look(`area ${digits}`, area);
    if (inside !== null) text += `<path d="${inside}" ${use(fill, "fill")}/>`;
    if (width > 0) {
      const pattern = [...stroke.dash], pen = [scale, width, cap, join], cut = [digits, offset, ...pattern];
      const plain = [scale, width, ...cut].every(n => typeof n === "number") && [cap, join].every(name => typeof name === "string");
      const see = plain ? look : (key, make) => make(path);
      const line = see(`line ${cut}`, path => {
        const line = dash(path, pattern, offset), long = line.contours.reduce((sum, { knots }) => sum + knots.length, 0) > 500;
        return long ? data(line, digits) : line;
      });
      const long = typeof line === "string";
      const shape = long ? line : see(`outline ${pen} ${cut}`, () => data(outline(line, { width, cap, join }, 0.1 / scale), digits));
      if (long) text += `<path d="${shape}" fill="none" ${use(stroke.paint, "stroke")} stroke-width="${width}"` +
        ` stroke-linecap="${svg[cap]}" stroke-linejoin="${svg[join]}" stroke-miterlimit="10"/>`;
      else if (shape) text += `<path d="${shape}" ${use(stroke.paint, "fill")}/>`;
    }
    return text;
  }).join("");
  const x = width / 2 - scale * center[0], y = height / 2 + scale * center[1];
  return (defs.length ? `<defs>${defs.join("")}</defs>` : "") + `<g transform="matrix(${scale} 0 0 ${-scale} ${x} ${y})">${shapes}</g>`;
}
