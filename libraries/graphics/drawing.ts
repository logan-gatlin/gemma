import { array, choice, number, optional, struct, union, vector, type Numbers, type Transform, type ValueOf, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { clamp, light, memo } from "@gemma/core/internal.ts";
import { bounds as pathBounds, mapped as mappedPath, path, type Contour, type Knot, type Matrix, type Path } from "./knots.ts";
import { finer, rgba, type Stop } from "./stops.ts";
import { dash, outline, penOf } from "./stroke.ts";

const { abs, hypot, max, min, round, sqrt } = Math;
export const caps = ["Flat", "Round", "Square"] as const, joins = ["Sharp", "Round", "Cut"] as const;
const paint = union(vector(4), vector(3), struct({
  gradient: choice("Linear", "Radial"), from: vector(2), to: vector(2), stops: array(union(vector(5), vector(4))),
}, "gradient"));
const type = { ...struct({
  layers: array(struct({
    path: union(array(struct({ path: path(), at: vector(6) })), path()),
    fill: optional(paint),
    stroke: optional(struct({
      paint, width: number(), dash: array(number()), offset: number(),
      cap: choice(...caps), join: choice(...joins),
    }, "stroke")),
  })),
}, "drawing"), type: "drawing" } as const;
export const drawing = () => type;
export type Drawing = ValueOf<typeof type>;
export type Layer = Drawing["layers"][number];
export type Paint = ValueOf<typeof paint>;
export type Gradient = Exclude<Paint, Numbers>;
export type Part = { readonly path: Path; readonly at: Matrix };
type Inked = Vector4 | Omit<Gradient, "stops"> & { readonly stops: readonly Stop[] };
export type Look = ReturnType<typeof lookOf>;

const { isFrozen } = Object, sure = new WeakSet(), spots = [0, 1, 2, 3, 4, 5];
const held = (value: object, keys: Iterable<PropertyKey>) => isFrozen(value) && [...keys].every(key => Object.getOwnPropertyDescriptor(value, key)?.writable === false);
const lasting = (contour: Contour) => sure.has(contour) || held(contour, ["closed", "knots"]) && held(contour.knots, contour.knots.keys()) &&
  contour.knots.every(knot => held(knot, spots)) && !!sure.add(contour);
const lasts = (path: Path) => sure.has(path) || held(path, ["contours"]) && held(path.contours, path.contours.keys()) && path.contours.every(contour => !contour || lasting(contour)) && !!sure.add(path);
export const once = <T>(build: (contour: Contour) => T) => {
  const known = memo(build);
  return (contour: Contour) => lasting(contour) ? known(contour) : build(contour);
};

const isColor = (paint: Paint | Inked): paint is Vector3 | Vector4 => Array.isArray(paint);
const inked = (paint: Paint): Inked => isColor(paint) ? rgba(paint)
  : { ...paint, stops: paint.stops.map(([at, r, g, b, a]): Stop => [at, ...rgba([r, g, b, a])]) };
export const lookOf = ({ fill, stroke }: Omit<Layer, "path">) => ({
  ...(fill && { fill: inked(fill) }), ...(stroke && { stroke: { ...stroke, paint: inked(stroke.paint) } }),
});

type Pen = NonNullable<Layer["stroke"]>;
export type Sketch = Omit<Layer, "stroke"> & { readonly stroke?: Pick<Pen, "paint" | "width"> & Partial<Pen> };
export const drawings = {
  from(layers: readonly (Sketch | null)[]): Drawing {
    return { layers: layers.filter(layer => layer !== null).map(({ stroke, fill, ...rest }) => ({
      ...rest, ...lookOf({ fill, stroke: stroke && penOf(stroke) }),
    })) };
  },
};

export function repaint<P extends Paint | Inked>(paint: P, matrix: Matrix): P {
  if (isColor(paint)) return paint;
  const [a, b, c, d, e, f] = matrix;
  const at = ([x, y]: Vector2): Vector2 => [a * x + c * y + e, b * x + d * y + f];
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

export const chain = ([a, b, c, d, e, f]: Matrix, [g, h, i, j, k, l]: Matrix): Matrix =>
  [a * g + c * h, b * g + d * h, a * i + c * j, b * i + d * j, a * k + c * l + e, b * k + d * l + f];
export const still: Matrix = [1, 0, 0, 1, 0, 0];
const isPath = <T extends object>(value: Path | T): value is Path => "contours" in value;
const unbroken = (path: Path): Path => path.contours.every(Boolean) ? path : { ...path, contours: path.contours.filter(Boolean) };
export const partsOf = (path: Layer["path"]): readonly Part[] => isPath(path) ? [{ path: unbroken(path), at: still }] : path.filter(Boolean);
export function frozen<T>(value: T): T {
  if (value === null || typeof value !== "object" || isFrozen(value)) return value;
  Object.values(value).forEach(frozen);
  return Object.freeze(value);
}
const places = memo((): { readonly at: Matrix; sights: number; contours: Path["contours"] | null }[] => []);
function placed({ path, at }: Part) {
  const known = isFrozen(path) ? places(path) : [], last = known.find(place => at.every((n, i) => n === place.at[i]));
  if (!last && known.unshift({ at: [...at], sights: 1, contours: null }) > 3) known.pop();
  if (last?.contours) return last.contours;
  const { contours } = mappedPath(path, at);
  return last && ++last.sights > 2 && lasts(path) ? last.contours = frozen(contours) : contours;
}
export const stacked = <T>(lists: readonly (readonly (T | null)[] | null | undefined)[]) => lists.flatMap(list => list ?? []).filter(item => item !== null);
export const gathered = (path: Layer["path"]): Path => isPath(path) ? unbroken(path) : { contours: partsOf(path).flatMap(placed) };
const onePath = (path: Layer["path"]): Path => isPath(path) ? unbroken(path) : { contours: partsOf(path).flatMap(({ path, at }) => mappedPath(path, at).contours) };
export const layerOf = (layer: Layer) => ({ ...layer, path: onePath(layer.path) });
export const layersOf = ({ layers }: Drawing) => layers.filter(Boolean).map(layerOf);

export function mapped(value: Path, matrix: Matrix): Path;
export function mapped(value: Drawing, matrix: Matrix): Drawing;
export function mapped(value: Path | Drawing, matrix: Matrix): Path | Drawing;
export function mapped(value: Path | Drawing, matrix: Matrix) {
  if (matrix.every((n, i) => n === still[i])) return value;
  if (isPath(value)) return mappedPath(value, matrix);
  const scale = sqrt(abs(matrix[0] * matrix[3] - matrix[1] * matrix[2]));
  return {
    ...value, layers: value.layers.filter(Boolean).map(layer => {
      const { fill, stroke } = lookOf(layer);
      return {
        path: partsOf(layer.path).map(({ path, at }) => ({ path, at: chain(matrix, at) })),
        ...(fill && { fill: repaint(fill, matrix) }),
        ...(stroke && { stroke: {
          ...stroke, paint: repaint(stroke.paint, matrix),
          width: stroke.width * scale, offset: stroke.offset * scale, dash: stroke.dash.map(n => n * scale),
        } }),
      };
    }),
  };
}
export function transformed(value: Path, by: Transform<2>): Path;
export function transformed(value: Drawing, by: Transform<2>): Drawing;
export function transformed(value: Path | Drawing, { x, y, origin }: Transform<2>) {
  return mapped(value, [x[0], x[1], y[0], y[1], origin[0], origin[1]]);
}

const reach = { Flat: 0, Round: 1, Square: Math.SQRT2 };

export function bounds(value: Path | Drawing) {
  if (isPath(value)) return pathBounds(value);
  return value.layers.filter(Boolean).flatMap(layer => {
    const { path, fill, stroke } = layerOf(layer), box = pathBounds(path);
    if (!box) return [];
    const shut = path.contours.filter(contour => contour.closed);
    const area = fill && (shut.length === path.contours.length ? box : pathBounds({ contours: shut }));
    if (!stroke || !(stroke.width > 0)) return [area];
    const { width, cap, dash } = stroke, ends = dash.length ? width / 2 * reach[cap] : 0;
    const fine = 1e-5 * (max(box[2] - box[0], box[3] - box[1]) + width);
    const grown: Vector4 | null = ends ? [box[0] - ends, box[1] - ends, box[2] + ends, box[3] + ends] : null;
    return [area, pathBounds(outline(path, stroke, fine)), grown];
  }).filter(box => !!box).reduce((all: Vector4 | null, box): Vector4 => all
    ? [min(all[0], box[0]), min(all[1], box[1]), max(all[2], box[2]), max(all[3], box[3])] : box, null);
}

export const boxOf = memo((value: Path | Drawing): Vector4 => bounds(value) ?? [0, 0, 0, 0]);

export const lightness = memo(({ layers }: Drawing) => {
  const levels = new Float64Array(101);
  let rest = 0;
  const add = ([r, g, b, a]: Numbers, weight: number) => {
    const { linear, brightness } = light, seen = clamp(1.16 * Math.cbrt(brightness(linear(r), linear(g), linear(b))) - 0.16);
    levels[round(100 * seen)] += weight * a, rest += weight * a / 8;
  };
  for (const layer of layers.filter(Boolean)) {
    const { fill, stroke } = lookOf(layer), many = isPath(layer.path) ? 1 : layer.path.length;
    for (const paint of [fill, stroke && stroke.width > 0 ? stroke.paint : undefined]) {
      if (!paint) continue;
      if (isColor(paint)) add(paint, many);
      else for (const [, ...color] of paint.stops) add(color, many / paint.stops.length);
    }
  }
  let level = rest > 0 ? 100 : 0;
  while (level && (rest -= levels[level]) > 0) level--;
  return level / 100;
});

const texts = once((): string[] => []);
export const data = ({ contours }: Path, digits = 2) => contours.filter(Boolean).map(contour => texts(contour)[digits] ??= written(contour, digits)).join("");

function written({ closed, knots }: Contour, digits: number) {
  if (!knots.length) return "";
  const unit = 10 ** digits, n = (value: number) => round(value * unit) / unit || 0;
  let text = `M${n(knots[0][0])} ${n(knots[0][1])}`;
  for (let i = 1; i < knots.length + (closed ? 1 : 0); i++) {
    const a = knots[i - 1], b = knots[i % knots.length];
    if (a[4] || a[5] || b[2] || b[3]) text += `C${n(a[0] + a[4])} ${n(a[1] + a[5])} ${n(b[0] + b[2])} ${n(b[1] + b[3])} ${n(b[0])} ${n(b[1])}`;
    else if (i < knots.length) text += `L${n(b[0])} ${n(b[1])}`;
  }
  return text + (closed ? "Z" : knots.length > 1 ? "" : "h0");
}

function numbersOf({ contours }: Path) {
  const parts: [closed: boolean, knots: readonly Knot[], length: number][] = [];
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

function pathOf(numbers: Float64Array): Path {
  let at = 1;
  return { contours: Array.from({ length: numbers[0] }, () => {
    const closed = numbers[at++] === 1, count = numbers[at++];
    return { closed, knots: Array.from({ length: count }, (): Knot => [numbers[at++], numbers[at++], numbers[at++], numbers[at++], numbers[at++], numbers[at++]]) };
  }) };
}

const known: { readonly bytes: Buffer; readonly results: Map<string, unknown> }[] = [], seen = new Set<number>(), fixed = new WeakMap<Path, Float64Array>();
const most = { paths: 32, results: 6, size: 1.6e7, marks: 256 };

const markOf = ({ contours }: Path) => contours.reduce((sum, { knots: [knot] }) =>
  knot ? (31 * sum + knot[0] + 7 * knot[1]) % 1e9 : sum, contours.length);

function again(mark: number) {
  const met = seen.delete(mark);
  seen.add(mark);
  const [oldest] = seen;
  if (seen.size > most.marks) seen.delete(oldest);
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

export type Recall = <T>(key: string, make: (path: Path) => T) => T;
export function recall(given: Path): Recall {
  const path = unbroken(given);
  let numbers: Float64Array | null | undefined = fixed.get(path);
  if (!numbers && again(markOf(path))) {
    numbers = numbersOf(path);
    if (numbers && lasts(path)) fixed.set(path, numbers);
  }
  if (!numbers) return (_, make) => make(path);
  const held = numbers, bytes = Buffer.from(held.buffer), at = known.findIndex(entry => entry.bytes.equals(bytes));
  const entry = at < 0 ? { bytes, results: new Map<string, unknown>() } : known.splice(at, 1)[0], { results } = entry;
  let copy: Path | undefined;
  known.unshift(entry), trim();
  return <T>(key: string, make: (path: Path) => T) => {
    const result = results.has(key) ? results.get(key) as T : make(copy ??= pathOf(held));
    results.delete(key), results.set(key, result);
    const [oldest] = results.keys();
    if (results.size > most.results) results.delete(oldest);
    trim();
    return result;
  };
}

const svg = { Flat: "butt", Round: "round", Square: "square", Sharp: "miter", Cut: "bevel" };
export const channel = (n: number) => round(255 * clamp(n));
const color = (paint: Numbers) => `rgb(${channel(paint[0])},${channel(paint[1])},${channel(paint[2])})`;

export interface Sheet { readonly width: number; readonly height: number; readonly scale?: number; readonly center?: Vector2; readonly id?: string }
export function markup({ layers }: Drawing, { width, height, scale = 1, center = [0, 0], id = "g" }: Sheet) {
  const digits = max(0, min(6, Math.ceil(Math.log10(scale)) + 2)), defs: string[] = [];
  const use = (paint: Inked, name: string) => {
    if (isColor(paint)) return `${name}="${color(paint)}" ${name}-opacity="${paint[3]}"`;
    const key = `${id}${defs.length}`, [x1, y1] = paint.from, [x2, y2] = paint.to;
    const stops = finer(paint.stops).map(([at, ...c]) => `<stop offset="${at}" stop-color="${color(c)}" stop-opacity="${c[3]}"/>`).join("");
    const kind = paint.gradient.toLowerCase(), r = hypot(x2 - x1, y2 - y1);
    defs.push(`<${kind}Gradient id="${key}" gradientUnits="userSpaceOnUse" ${kind === "radial"
      ? `cx="${x1}" cy="${y1}" r="${r}"` : `x1="${x1}" y1="${y1}" x2="${x2}" y2="${y2}"`}>${stops}</${kind}Gradient>`);
    return `${name}="url(#${key})"`;
  };
  const shapes = layers.filter(Boolean).map(layer => {
    const { fill, stroke } = lookOf(layer), whole = gathered(layer.path);
    const area = ({ contours }: Path) => {
      const closed = { contours: contours.filter(contour => contour.closed) };
      return closed.contours.length ? data(closed, digits) : null;
    };
    const steady = whole.contours.every(lasting), look: Recall = steady && !(stroke && stroke.width > 0) ? (_, make) => make(whole) : recall(whole);
    let text = "";
    const inside = !fill ? null : steady ? area(whole) : look(`area ${digits}`, area);
    if (fill && inside !== null) text += `<path d="${inside}" ${use(fill, "fill")}/>`;
    if (stroke && stroke.width > 0) {
      const { width, cap, join, offset } = stroke, pattern = [...stroke.dash], pen = [scale, width, cap, join], cut = [digits, offset, ...pattern];
      const line = look(`line ${cut}`, path => {
        const line = dash(path, pattern, offset), long = line.contours.reduce((sum, { knots }) => sum + knots.length, 0) > 500;
        return long ? data(line, digits) : line;
      });
      const long = typeof line === "string";
      const shape = long ? line : look(`outline ${pen} ${cut}`, () => data(outline(line, { width, cap, join }, 0.1 / scale), digits));
      if (long) text += `<path d="${shape}" fill="none" ${use(stroke.paint, "stroke")} stroke-width="${width}"` +
        ` stroke-linecap="${svg[cap]}" stroke-linejoin="${svg[join]}" stroke-miterlimit="10"/>`;
      else if (shape) text += `<path d="${shape}" ${use(stroke.paint, "fill")}/>`;
    }
    return text;
  }).join("");
  const x = width / 2 - scale * center[0], y = height / 2 + scale * center[1];
  return (defs.length ? `<defs>${defs.join("")}</defs>` : "") + `<g transform="matrix(${scale} 0 0 ${-scale} ${x} ${y})">${shapes}</g>`;
}
