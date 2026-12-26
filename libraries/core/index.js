import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";

export function node(definition) {
  return definition;
}

export function number() {
  return "number";
}
export function boolean() {
  return "boolean";
}
export function string() {
  return "string";
}

export function input(kind, value = null, words = "", options) {
  return { input: kind, value, words, ...options };
}

export function output(kind, words = "") {
  return { output: kind, words };
}

export function any() {
  return "any";
}

export function one() {
  return "one";
}

export const endings = {
  Images: ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "exr", "hdr"],
  Films: ["mp4", "mov", "m4v", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "mxf", "wmv", "flv", "ogv", "gif"],
  Sounds: ["wav", "flac", "mp3", "m4a", "aac", "ogg", "oga", "opus", "aiff", "aif", "caf", "mka", "webm", "mkv", "mp4", "mov"],
  Models: ["glb", "gltf", "obj", "stl", "ply"],
  Texts: ["txt", "csv", "tsv", "json", "geojson", "xml", "rss", "atom", "svg", "html", "htm", "md", "log", "srt", "vtt", "ics", "gpx", "kml", "yaml", "yml"],
};

const refused = what => `Gemma may not read this ${what}`, faults = {
  ENOENT: what => `There is no such ${what}`, EACCES: refused, EPERM: refused,
  EISDIR: () => "This is a folder, not a file", ENOTDIR: () => "This is a file, not a folder",
};
export const fileFault = (error, path, what = "file") => `${typeof error === "string" ? error : faults[error.code]?.(what) ?? error.message}: ${path}`;

const caches = {
  darwin: () => join(homedir(), "Library", "Caches"),
  win32: () => process.env.LOCALAPPDATA || join(homedir(), "AppData", "Local"),
}[process.platform] ?? (() => isAbsolute(process.env.XDG_CACHE_HOME ?? "") ? process.env.XDG_CACHE_HOME : join(homedir(), ".cache"));

export const cacheFolder = (...names) => join(caches(), "gemma", ...names);

export function plural(count, thing) {
  return `${count.toLocaleString("en")} ${thing}${count === 1 ? "" : "s"}`;
}

export const now = () => performance.now() / 1000;
export function momentOf({ inputs, ports, connected }) {
  if (ports) return ports.time.connected ? ports.time.value : now();
  return connected.includes("time") ? inputs.time : now();
}
export function wrapped(position, length, loop = true) {
  if (position === null || loop === null) return null;
  if (!loop || !(length > 0)) return position;
  const rest = position % length;
  return rest < 0 ? rest + length : rest;
}

export const clamp = (n, low = 0, high = 1) => Math.max(low, Math.min(high, n));
export function rangeOf(list) {
  let low = Infinity, high = -Infinity;
  for (const n of list) low = Math.min(low, n), high = Math.max(high, n);
  return [low, high];
}

export function memo(build) {
  const known = new WeakMap();
  return key => {
    if (!known.has(key)) known.set(key, build(key));
    return known.get(key);
  };
}

export function mustMatch(names, a, b) {
  if (a.length !== b.length) throw `${names[0]} has ${plural(a.length, "item")}, but ${names[1]} has ${b.length.toLocaleString("en")}`;
}
export function atMost(count, most, things) {
  if (count > most) throw `At most ${most.toLocaleString("en")} ${things} work, not ${count.toLocaleString("en")}`;
}

export function texture(options = {}) {
  return { texture: { width: "*", height: "*", ...options } };
}

export function sound() {
  return "sound";
}

export function mesh(attributes) {
  return { mesh: attributes };
}

export function array(items, length = "*") {
  if (length !== "*" && (!Number.isInteger(length) || length < 0 || length > 0xffffffff)) {
    throw new RangeError('array length must be "*" or a non-negative integer up to 4294967295');
  }
  return { length, items };
}

export function vector(length) {
  const open = arguments.length === 0;
  if (!open && (!Number.isInteger(length) || length < 0 || length > 0xffffffff)) {
    throw new RangeError("vector length must be a non-negative integer up to 4294967295");
  }
  return { ...array(number(), open ? "*" : length), vector: true };
}

export function color(channels) {
  return channels === undefined ? union(color(3), color(4)) : { ...vector(channels), name: "color" };
}

export function variadic(kind, value = null, words = "", options) {
  return { variadic: kind, value, words, ...options };
}


export function struct(fields, name) {
  return name === undefined ? { fields } : { fields, name };
}
export function points(columns, name, length) {
  return { ...array(struct(columns, name), length), points: true };
}
export function tuple(...items) {
  return { tuple: items };
}
export function optional(shape) {
  return { optional: shape };
}
export function literal(value) {
  if (value !== null && !["boolean", "string"].includes(typeof value) && !Number.isFinite(value)) {
    throw new TypeError("literal requires a finite number, boolean, string or null");
  }
  return { literal: value };
}
export function union(...shapes) {
  if (!shapes.length) throw new TypeError("union requires at least one shape");
  return { union: shapes };
}

function toolkit(name) {
  const place = Symbol.for("gemma.ui"), current = () => globalThis[place][name];
  return new Proxy(Object.create(null), {
    get: (_, key) => current()[key],
    has: (_, key) => key in current(),
    ownKeys: () => Reflect.ownKeys(current()),
    getOwnPropertyDescriptor(_, key) {
      const field = Object.getOwnPropertyDescriptor(current(), key);
      if (field) return { ...field, configurable: true };
    },
  });
}

export const ui = toolkit("ui");
export const gp = toolkit("gp");
export const instruments = toolkit("instruments");

export function choice(...values) {
  return union(...values.map(literal));
}

export function integer({ min = Number.MIN_SAFE_INTEGER, max = Number.MAX_SAFE_INTEGER } = {}) {
  if (!Number.isSafeInteger(min) || !Number.isSafeInteger(max) || min > max)
    throw RangeError("Invalid integer bounds");
  const low = min > Number.MIN_SAFE_INTEGER, high = max < Number.MAX_SAFE_INTEGER;
  const range = low && high ? ` from ${min} to ${max}` : low ? ` of at least ${min}` : high ? ` of at most ${max}` : "";
  return value => {
    if (!Number.isSafeInteger(value) || value < min || value > max) throw `This needs a whole number${range}`;
  };
}

export function mapLength(shape, transform) {
  if (shape.union) return union(...shape.union.map((item) => mapLength(item, transform)));
  if (shape.literal === null) return shape;
  const n = shape.tuple?.length ?? shape.length;
  const members = shape.tuple && [...new Set(shape.tuple)];
  const items = shape.items ?? (members?.length > 1 ? union(...members) : members?.[0] ?? number());
  return array(items, typeof n === "number" ? transform(n) : "*");
}

export const members = shape => shape.union ? shape.union.flatMap(members) : shape.literal === null ? [] : [shape];

export const inWords = (shape, form = "one") => "\ue000" + JSON.stringify({ [form]: shape }) + "\ue001";

export const isList = shape => members(shape).some(({ items, vector }) => items !== undefined && !vector);

export function itemOf(shape) {
  const items = members(shape).flatMap(list => list.tuple ?? list.items ?? []).flatMap(members);
  const kinds = [...new Map(items.map(item => [JSON.stringify(item), item])).values()];
  return !kinds.length || kinds.includes(any()) ? any() : kinds.length > 1 ? union(...kinds) : kinds[0];
}

export function lengthOf(shape) {
  const lengths = new Set(members(shape).map(({ tuple, items, length }) => tuple?.length ?? (items !== undefined && typeof length === "number" ? length : "*")));
  return lengths.size === 1 ? lengths.values().next().value : "*";
}

export function transform(dimensions) {
  if (dimensions !== 2 && dimensions !== 3) throw RangeError("A transform has 2 or 3 dimensions");
  const names = ["x", "y", "z"].slice(0, dimensions);
  return struct(Object.fromEntries([...names, "origin"].map(name => [name, vector(dimensions)])), dimensions + "D transform");
}

export const vectors = Object.freeze({
  plus: (a, b, share = 1) => a.map((n, i) => n + share * b[i]),
  minus: (a, b) => a.map((n, i) => n - b[i]),
  times: (a, share) => a.map(n => n * share),
  mix: (a, b, share) => a.map((n, i) => n + (b[i] - n) * share),
  dot: (a, b) => a[0] * b[0] + a[1] * b[1] + (a.length > 2 ? a[2] * b[2] : 0),
  cross: (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
  unit(v) {
    const length = Math.hypot(...v);
    return length > 0 && length < Infinity ? v.map(n => n / length + 0) : null;
  },
});

export const transforms = (() => {
  const { plus, times, dot, cross, unit } = vectors;
  const flat = t => t.z === undefined;
  const lift = v => v.length === 2 ? [v[0], v[1], 0] : v;
  const make = (axes, origin) => {
    const [x, y, z, o] = [...axes, ...(axes.length === 2 ? [undefined] : []), origin].map(v => v?.map(n => n || 0));
    return z ? { x, y, z, origin: o } : { x, y, origin: o };
  };
  const solid = t => flat(t) ? make([lift(t.x), lift(t.y), [0, 0, 1]], lift(t.origin)) : t;

  const quarters = [1, 0, -1, 0];
  function circle(degrees, side) {
    const angle = degrees % 360, quarter = angle / 90;
    return quarter === Math.trunc(quarter) ? quarters[quarter + 4 - side & 3] : side ? Math.sin(angle * Math.PI / 180) : Math.cos(angle * Math.PI / 180);
  }
  const turn = degrees => [circle(degrees, 0), circle(degrees, 1)];
  function axes(a, b, c, into = new Float64Array(9)) {
    const cx = circle(a, 0), sx = circle(a, 1), cy = circle(b, 0), sy = circle(b, 1), cz = circle(c, 0), sz = circle(c, 1);
    into[0] = cz * cy, into[1] = sz * cy, into[2] = -sy;
    into[3] = cz * sy * sx - sz * cx, into[4] = sz * sy * sx + cz * cx, into[5] = cy * sx;
    into[6] = cz * sy * cx + sz * sx, into[7] = sz * sy * cx - cz * sx, into[8] = cy * cx;
    return into;
  }

  function direction(t, v) {
    if (flat(t) && v.length === 2)
      return [t.x[0] * v[0] + t.y[0] * v[1], t.x[1] * v[0] + t.y[1] * v[1]];
    const { x, y, z } = solid(t), [a, b, c] = lift(v);
    return [0, 1, 2].map(i => x[i] * a + y[i] * b + z[i] * c);
  }
  function point(t, p) {
    const moved = direction(t, p), origin = moved.length === 3 ? lift(t.origin) : t.origin;
    return plus(moved, origin);
  }

  function from({ position = [0, 0], rotation = 0, scale = 1, pivot = [0, 0] } = {}) {
    const deep = typeof rotation !== "number" || position.length === 3 || pivot.length === 3 || scale.length === 3;
    let ways;
    if (deep) {
      if (typeof rotation === "number") rotation = [0, 0, rotation];
      if (scale.length === 2) scale = [...scale, 1];
      const [a, b, c, d, e, f, g, h, i] = axes(...rotation);
      ways = [[a, b, c], [d, e, f], [g, h, i]];
    } else {
      const [c, s] = turn(rotation);
      ways = [[c, s], [-s, c]];
    }
    ways = ways.map((axis, i) => times(axis, typeof scale === "number" ? scale : scale[i]));
    const [p, v] = deep ? [lift(position), lift(pivot)] : [position, pivot];
    const held = direction(make(ways, p), v);
    return make(ways, p.map((n, i) => n + v[i] - held[i]));
  }

  function join(parent, child) {
    const inner = flat(parent) ? child : solid(child);
    const axes = [inner.x, inner.y, ...(flat(inner) ? [] : [inner.z])];
    return make(axes.map(axis => direction(parent, axis)), point(parent, inner.origin));
  }

  function cofactors(t) {
    if (flat(t)) return [[[t.y[1], -t.y[0]], [-t.x[1], t.x[0]]], t.x[0] * t.y[1] - t.x[1] * t.y[0]];
    const rows = [cross(t.y, t.z), cross(t.z, t.x), cross(t.x, t.y)];
    return [rows, dot(t.x, rows[0])];
  }

  function inverse(t) {
    const [rows, volume] = cofactors(t);
    const size = [t.x, t.y, ...(flat(t) ? [] : [t.z])].reduce((n, axis) => n * Math.hypot(...axis), 1);
    if (!(Math.abs(volume) > 1e-12 * size)) return null;
    const axes = rows.map((_, i) => rows.map(row => row[i] / volume));
    return make(axes, rows.map(row => -dot(row, t.origin) / volume));
  }

  function normal(t, n) {
    const both = flat(t) && n.length === 2, [rows, volume] = cofactors(both ? t : solid(t));
    const v = both ? n : lift(n), sign = volume < 0 ? -1 : 1;
    const turned = v.map((_, i) => rows.reduce((sum, row, j) => sum + sign * row[i] * v[j], 0));
    const length = Math.hypot(...turned);
    return turned.map(c => (length ? c / length : 0) || 0);
  }

  function rotation(t) {
    if (flat(t)) {
      const x = unit(t.x) ?? unit([t.y[1], -t.y[0]]) ?? [1, 0];
      return make([x, [-x[1], x[0]]], [0, 0]);
    }
    const x = unit(t.x) ?? unit(cross(t.y, t.z)) ?? [1, 0, 0];
    const across = v => unit(plus(v, x, -dot(v, x)));
    const y = across(t.y) ?? across(cross(t.z, x)) ?? across([0, 1, 0]) ?? [0, 0, 1];
    return make([x, y, cross(x, y)], [0, 0, 0]);
  }

  function matrix(t) {
    const { x, y, z, origin } = solid(t);
    return [...x, 0, ...y, 0, ...z, 0, ...origin, 1];
  }

  const identity = dimensions => from(dimensions === 3 ? { rotation: [0, 0, 0] } : {});
  return Object.freeze({ identity, axes, from, join, inverse, solid, point, direction, normal, rotation, matrix });
})();

export const light = (() => {
  const linear = c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  const display = c => c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
  return Object.freeze({
    linear, display, bytes: Float32Array.from({ length: 256 }, (_, n) => linear(n / 255)),
    brightness: (r, g, b) => (2126 * r + 7152 * g + 722 * b) / 10000,
    wgsl: `fn linearRGB(c: vec3f) -> vec3f {
  return select(pow(max(vec3f(0), (c + 0.055) / 1.055), vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}
fn displayRGB(c: vec3f) -> vec3f {
  return select(1.055 * pow(max(c, vec3f(0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}
fn brightnessOf(picture: vec4f) -> f32 {
  return dot(picture.rgb, vec3f(0.2126, 0.7152, 0.0722));
}
fn paintedOf(picture: vec4f) -> f32 {
  return displayRGB(vec3f(brightnessOf(picture) / max(picture.a, 1e-5))).r * picture.a;
}`,
  });
})();

const media = () => globalThis[Symbol.for("gemma.media")];

export const createTexture = (...args) => media().createTexture(...args);
export const createSound = (...args) => media().createSound(...args);
export const describeSound = (...args) => media().describeSound(...args);
export const createMesh = (...args) => media().createMesh(...args);
export const createPoints = (...args) => media().createPoints(...args);
export const readBuffer = (...args) => media().readBuffer(...args);
export const glance = (...args) => media().glance(...args);
export const mediaError = (...args) => media().mediaError(...args);
export const equalValues = (...args) => media().equalValues(...args);
export const withGaps = (...args) => media().withGaps(...args);
