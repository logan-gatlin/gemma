import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";
import type { Instruments, Surfaces, Widgets } from "./face.ts";
import type {
  Color, Config, Definition, Fields, Filled, Input, Inputs, Items, Kind, Literal, Made, Media, Mesh, Numbers, Output, Outputs, Picture, Placed, Points, Port, Role, Rows, Rules, Same, Shape, Side, Sound, Table, Transform, Transforms,
  Types, ValueOf, Variadic, Vector, Vector2, Vector3, Vectors, Wave,
} from "./types.ts";

export type * from "./types.ts";
export type * from "./face.ts";

export function node<
  C extends Table<unknown> = {}, V extends Rules = {}, I extends Inputs = {}, O extends Outputs = {}, T extends Types = {}, const R extends Made<O> = Made<O>, L = unknown, const A extends Table<Partial<Config<C, V, I, W>>> = {},
  Remembers extends boolean = false, Ticks extends boolean = false, Plays extends boolean = false, Drives extends boolean = false, Saves extends boolean = false, Ahead extends string | undefined = undefined, W extends Wave = never,
>(definition: Definition<C, V, I, O, T, R, L, A, Remembers, Ticks, Plays, Drives, Saves, Ahead, W>) {
  return definition;
}

const kindOf = <T>(shape: Shape | string) => shape as Kind<T>;

export function number() {
  return kindOf<number>("number");
}
export function boolean() {
  return kindOf<boolean>("boolean");
}
export function string() {
  return kindOf<string>("string");
}

export function input<T, const V extends NoInfer<T> | null = null>(kind: Kind<T>, value = null as V, words = "", options?: { readonly role?: Role }): Input<T, V> {
  return { input: kind, value, words, ...options };
}

export function output<T>(kind: Kind<T>, words = ""): Output<T> {
  return { output: kind, words };
}

export function any() {
  return kindOf<unknown>("any");
}

export function one() {
  return kindOf<unknown>("one");
}

export const endings = {
  Images: ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "exr", "hdr"],
  Films: ["mp4", "mov", "m4v", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "mxf", "wmv", "flv", "ogv", "gif"],
  Sounds: ["wav", "flac", "mp3", "m4a", "aac", "ogg", "oga", "opus", "aiff", "aif", "caf", "mka", "webm", "mkv", "mp4", "mov"],
  Models: ["glb", "gltf", "obj", "stl", "ply"],
  Texts: ["txt", "csv", "tsv", "json", "geojson", "xml", "rss", "atom", "svg", "html", "htm", "md", "log", "srt", "vtt", "ics", "gpx", "kml", "yaml", "yml"],
};

const refused = (what: string) => `Gemma may not read this ${what}`, faults: Table<(what: string) => string> = {
  ENOENT: what => `There is no such ${what}`, EACCES: refused, EPERM: refused,
  EISDIR: () => "This is a folder, not a file", ENOTDIR: () => "This is a file, not a folder",
};
export function fileFault(error: unknown, path: string, what = "file") {
  const { code = "", message = String(error) } = typeof error === "object" && error ? error as Partial<NodeJS.ErrnoException> : {};
  return `${faults[code]?.(what) ?? message}: ${path}`;
}

const places: Table<() => string> = {
  darwin: () => join(homedir(), "Library", "Caches"),
  win32: () => process.env.LOCALAPPDATA || join(homedir(), "AppData", "Local"),
}, caches = places[process.platform] ?? (() => {
  const { XDG_CACHE_HOME: own = "" } = process.env;
  return isAbsolute(own) ? own : join(homedir(), ".cache");
});

export const cacheFolder = (...names: string[]) => join(caches(), "gemma", ...names);

export function plural(count: number, thing: string) {
  return `${count.toLocaleString("en")} ${thing}${count === 1 ? "" : "s"}`;
}

export const now = () => performance.now() / 1000;
type Clocked = { readonly inputs: { readonly time: number | null }; readonly connected: readonly string[] } | { readonly ports: { readonly time: Port<number> } };
export function momentOf(context: Clocked) {
  if ("ports" in context) return context.ports.time.connected ? context.ports.time.value : now();
  return context.connected.includes("time") ? context.inputs.time : now();
}
export function wrapped(position: number, length: number): number;
export function wrapped(position: number | null, length: number | null, loop?: boolean | null): number | null;
export function wrapped(position: number | null, length: number | null, loop: boolean | null = true) {
  if (position === null || loop === null) return null;
  if (!loop || !length || length < 0) return position;
  const rest = position % length;
  return rest < 0 ? rest + length : rest;
}

export const keysOf = <K extends string>(table: Readonly<Record<K, unknown>>) => Object.keys(table) as K[];

export function filled<T extends object, K extends keyof T = keyof T>(values: T, ...names: readonly K[]): values is Filled<T, K> {
  return !(names.length ? names.map(name => values[name]) : Object.values(values)).includes(null);
}

export const clamp = (n: number, low = 0, high = 1) => Math.max(low, Math.min(high, n));
export function rangeOf(list: Iterable<number>): [number, number] {
  let low = Infinity, high = -Infinity;
  for (const n of list) low = Math.min(low, n), high = Math.max(high, n);
  return [low, high];
}

export function memo<Key extends object, T>(build: (key: Key) => T) {
  const known = new WeakMap<Key, { readonly made: T }>();
  return (key: Key) => {
    let old = known.get(key);
    if (!old) known.set(key, old = { made: build(key) });
    return old.made;
  };
}

type Long = { readonly length: number };
export function mustMatch(names: readonly [string, string], a: Long, b: Long) {
  if (a.length !== b.length) throw `${names[0]} has ${plural(a.length, "item")}, but ${names[1]} has ${b.length.toLocaleString("en")}`;
}
export function atMost(count: number, most: number, things: string) {
  if (count > most) throw `At most ${most.toLocaleString("en")} ${things} work, not ${count.toLocaleString("en")}`;
}

export function texture(options: { readonly width?: Side; readonly height?: Side } = {}) {
  return kindOf<Picture>({ texture: { width: "*", height: "*", ...options } });
}

export function sound() {
  return kindOf<Sound>("sound");
}

export function mesh(attributes: Table<Kind>) {
  return kindOf<Mesh>({ mesh: attributes });
}

export function array<T>(items: Kind<T>, length: Side = "*") {
  if (length !== "*" && (!Number.isInteger(length) || length < 0 || length > 0xffffffff)) {
    throw new RangeError('array length must be "*" or a non-negative integer up to 4294967295');
  }
  return kindOf<readonly T[]>({ length, items });
}

export function vector<N extends number = number>(...given: [length: N] | []) {
  const [length] = given;
  if (given.length && (length === undefined || !Number.isInteger(length) || length < 0 || length > 0xffffffff)) {
    throw new RangeError("vector length must be a non-negative integer up to 4294967295");
  }
  return kindOf<Vector<N>>({ length: length ?? "*", items: number(), vector: true });
}

export function color(): Kind<Color>;
export function color<N extends 3 | 4>(channels: N): Kind<Vector<N>>;
export function color(channels?: 3 | 4): Kind {
  return channels ? kindOf({ ...vector(channels) as Shape, name: "color" }) : union(color(3), color(4));
}

export function variadic<T, const V extends NoInfer<T> | null | ((row: number) => NoInfer<T>) = null>(
  kind: Kind<T>, value = null as V, words = "", options?: { readonly role?: Role; readonly min?: number },
): Variadic<T, V> {
  return { variadic: kind, value, words, ...options };
}

export function struct<F extends Table<Kind>>(fields: F, name?: string) {
  return kindOf<Fields<F>>(name === undefined ? { fields } : { fields, name });
}
export function points<F extends Table<Kind>>(columns: F, name?: string, length?: Side) {
  return kindOf<Points<Fields<F>>>({ ...array(struct(columns, name), length) as Shape, points: true });
}
export function tuple<const K extends readonly Kind[]>(...items: K) {
  return kindOf<{ readonly [I in keyof K]: ValueOf<K[I]> }>({ tuple: items });
}
export function optional<T>(shape: Kind<T>) {
  return kindOf<T | undefined>({ optional: shape });
}
export function literal<const T extends Literal>(value: T) {
  if (typeof value === "number" && !Number.isFinite(value)) throw new TypeError("literal requires a finite number, boolean, string or null");
  return kindOf<T>({ literal: value });
}
export function union<K extends readonly Kind[]>(...shapes: K) {
  if (!shapes.length) throw new TypeError("union requires at least one shape");
  return kindOf<ValueOf<K[number]>>({ union: shapes });
}

function toolkit<T extends object>(name: string): T {
  const current = () => Reflect.get(Reflect.get(globalThis, Symbol.for("gemma.ui")), name);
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

export const ui = toolkit<Widgets>("ui");
export const gp = toolkit<Surfaces>("gp");
export const instruments = toolkit<Instruments>("instruments");

export function choice<const T extends Literal>(...values: T[]) {
  return kindOf<T>({ union: values.map(value => literal(value)) });
}

export function integer({ min = Number.MIN_SAFE_INTEGER, max = Number.MAX_SAFE_INTEGER } = {}) {
  if (!Number.isSafeInteger(min) || !Number.isSafeInteger(max) || min > max)
    throw RangeError("Invalid integer bounds");
  const low = min > Number.MIN_SAFE_INTEGER, high = max < Number.MAX_SAFE_INTEGER;
  const range = low && high ? ` from ${min} to ${max}` : low ? ` of at least ${min}` : high ? ` of at most ${max}` : "";
  return (value: number) => {
    if (!Number.isSafeInteger(value) || value < min || value > max) throw `This needs a whole number${range}`;
  };
}

export function mapLength<T>(shape: Kind<T>, transform: (length: number) => Side): Kind<readonly Items<T>[]>;
export function mapLength(shape: Kind, transform: (length: number) => Side): Kind {
  if (shape.union) return union(...shape.union.map(item => mapLength(item, transform)));
  if (shape.literal === null) return shape;
  const n = shape.tuple?.length ?? shape.length;
  const members = shape.tuple && [...new Set(shape.tuple)];
  const items = shape.items ?? (members && members.length > 1 ? union(...members) : members?.[0] ?? number());
  return array(items, typeof n === "number" ? transform(n) : "*");
}

export const members = (shape: Kind): readonly Kind[] => shape.union ? shape.union.flatMap(members) : shape.literal === null ? [] : [shape];

export const inWords = (shape: Kind, form = "one") => "\ue000" + JSON.stringify({ [form]: shape }) + "\ue001";

export const isList = (shape: Kind) => members(shape).some(({ items, vector }) => items !== undefined && !vector);

export function itemOf<T>(shape: Kind<T>): Kind<Items<T>>;
export function itemOf(shape: Kind): Kind {
  const items = members(shape).flatMap(list => list.tuple ?? list.items ?? []).flatMap(members);
  const kinds = [...new Map(items.map(item => [JSON.stringify(item), item])).values()];
  return !kinds.length || kinds.includes(any()) ? any() : kinds.length > 1 ? union(...kinds) : kinds[0];
}

export function lengthOf(shape: Kind): Side {
  const lengths = new Set(members(shape).map(({ tuple, items, length }) => tuple?.length ?? (items !== undefined && typeof length === "number" ? length : "*")));
  const [length = "*", ...others] = lengths;
  return others.length ? "*" : length;
}

export function transform<N extends 2 | 3>(dimensions: N) {
  if (dimensions !== 2 && dimensions !== 3) throw RangeError("A transform has 2 or 3 dimensions");
  const names = ["x", "y", "z"].slice(0, dimensions), fields = Object.fromEntries([...names, "origin"].map(name => [name, vector(dimensions)]));
  return kindOf<Transform<N>>({ fields, name: dimensions + "D transform" });
}

const each = <V extends Numbers>(v: V, change: (n: number, i: number) => number) => v.map(change) as Same<V>;
export const vectors: Vectors = Object.freeze({
  plus: <V extends Numbers>(a: V, b: Numbers, share = 1) => each(a, (n, i) => n + share * b[i]),
  minus: <V extends Numbers>(a: V, b: Numbers) => each(a, (n, i) => n - b[i]),
  times: <V extends Numbers>(a: V, share: number) => each(a, n => n * share),
  mix: <V extends Numbers>(a: V, b: Numbers, share: number) => each(a, (n, i) => n + (b[i] - n) * share),
  dot: (a: Numbers, b: Numbers) => a[0] * b[0] + a[1] * b[1] + (a.length > 2 ? a[2] * b[2] : 0),
  cross: (a: Vector3, b: Vector3): Vector3 => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]],
  unit<V extends Numbers>(v: V) {
    const length = Math.hypot(...v);
    return length > 0 && length < Infinity ? each(v, n => n / length + 0) : null;
  },
});

export const transforms = ((): Transforms => {
  const { plus, times, dot, cross, unit } = vectors;
  type Way = Vector2 | Vector3;
  const isFlat = (t: Transform): t is Transform<2> => t.z === undefined;
  const lift = (v: Way): Vector3 => v.length === 2 ? [v[0], v[1], 0] : v;
  const clean = <V extends Numbers>(v: V) => each(v, n => n || 0);
  const plane = (x: Vector2, y: Vector2, origin: Vector2): Transform<2> => ({ x: clean(x), y: clean(y), origin: clean(origin) });
  const space = (x: Vector3, y: Vector3, z: Vector3, origin: Vector3): Transform<3> => ({ x: clean(x), y: clean(y), z: clean(z), origin: clean(origin) });
  const solid = (t: Transform) => isFlat(t) ? space(lift(t.x), lift(t.y), [0, 0, 1], lift(t.origin)) : t;

  const quarters = [1, 0, -1, 0];
  function circle(degrees: number, side: 0 | 1) {
    const angle = degrees % 360, quarter = angle / 90;
    return quarter === Math.trunc(quarter) ? quarters[quarter + 4 - side & 3] : side ? Math.sin(angle * Math.PI / 180) : Math.cos(angle * Math.PI / 180);
  }
  function axes(a: number, b: number, c: number): Float64Array;
  function axes<T extends Rows>(a: number, b: number, c: number, into: T): T;
  function axes(a: number, b: number, c: number, into: Rows = new Float64Array(9)) {
    const cx = circle(a, 0), sx = circle(a, 1), cy = circle(b, 0), sy = circle(b, 1), cz = circle(c, 0), sz = circle(c, 1);
    into[0] = cz * cy, into[1] = sz * cy, into[2] = -sy;
    into[3] = cz * sy * sx - sz * cx, into[4] = sz * sy * sx + cz * cx, into[5] = cy * sx;
    into[6] = cz * sy * cx + sz * sx, into[7] = sz * sy * cx - cz * sx, into[8] = cy * cx;
    return into;
  }

  const level = ({ x, y }: Transform<2>, v: Vector2): Vector2 => [x[0] * v[0] + y[0] * v[1], x[1] * v[0] + y[1] * v[1]];
  function deep(t: Transform, v: Way): Vector3 {
    const { x, y, z } = solid(t), [a, b, c] = lift(v), along = (i: 0 | 1 | 2) => x[i] * a + y[i] * b + z[i] * c;
    return [along(0), along(1), along(2)];
  }
  const direction = (t: Transform, v: Way) => isFlat(t) && v.length === 2 ? level(t, v) : deep(t, v);
  const point = (t: Transform, p: Way) => isFlat(t) && p.length === 2 ? plus(level(t, p), t.origin) : plus(deep(t, p), lift(t.origin));

  function from({ position = [0, 0], rotation = 0, scale = 1, pivot = [0, 0] }: Placed = {}): Transform {
    if (typeof rotation === "number" && position.length === 2 && pivot.length === 2 && (typeof scale === "number" || scale.length === 2)) {
      const [across, up] = typeof scale === "number" ? [scale, scale] : scale, c = circle(rotation, 0), s = circle(rotation, 1);
      const x = times([c, s], across), y = times([-s, c], up), held = level(plane(x, y, position), pivot);
      return plane(x, y, [position[0] + pivot[0] - held[0], position[1] + pivot[1] - held[1]]);
    }
    const [a, b, c, d, e, f, g, h, i] = typeof rotation === "number" ? axes(0, 0, rotation) : axes(...rotation), p = lift(position), v = lift(pivot);
    const [across, up, out = 1] = typeof scale === "number" ? [scale, scale, scale] : scale;
    const x = times([a, b, c], across), y = times([d, e, f], up), z = times([g, h, i], out), held = deep(space(x, y, z, p), v);
    return space(x, y, z, [p[0] + v[0] - held[0], p[1] + v[1] - held[1], p[2] + v[2] - held[2]]);
  }

  function join(parent: Transform, child: Transform): Transform {
    if (isFlat(parent) && isFlat(child)) return plane(level(parent, child.x), level(parent, child.y), plus(level(parent, child.origin), parent.origin));
    const { x, y, z, origin } = solid(child);
    return space(deep(parent, x), deep(parent, y), deep(parent, z), plus(deep(parent, origin), lift(parent.origin)));
  }

  function sides({ x, y, z }: Transform<3>) {
    const rows = [cross(y, z), cross(z, x), cross(x, y)] as const;
    return { rows, volume: dot(x, rows[0]) };
  }
  const area = ({ x, y }: Transform<2>) => x[0] * y[1] - x[1] * y[0];
  const thin = (volume: number, axes: readonly Way[]) => !(Math.abs(volume) > 1e-12 * axes.reduce((n, axis) => n * Math.hypot(...axis), 1));

  function inverse(t: Transform): Transform | null {
    if (isFlat(t)) {
      const { x, y, origin } = t, volume = area(t);
      if (thin(volume, [x, y])) return null;
      return plane([y[1] / volume, -x[1] / volume], [-y[0] / volume, x[0] / volume], [-dot([y[1], -y[0]], origin) / volume, -dot([-x[1], x[0]], origin) / volume]);
    }
    const { rows: [a, b, c], volume } = sides(t), { origin } = t, axis = (i: 0 | 1 | 2): Vector3 => [a[i] / volume, b[i] / volume, c[i] / volume];
    return thin(volume, [t.x, t.y, t.z]) ? null : space(axis(0), axis(1), axis(2), [-dot(a, origin) / volume, -dot(b, origin) / volume, -dot(c, origin) / volume]);
  }

  function normal(t: Transform, n: Way): Way {
    const whole = <V extends Way>(v: V) => {
      const length = Math.hypot(...v);
      return each(v, c => (length ? c / length : 0) || 0);
    };
    if (isFlat(t) && n.length === 2) {
      const { x, y } = t, sign = area(t) < 0 ? -1 : 1;
      return whole([sign * y[1] * n[0] - sign * x[1] * n[1], -sign * y[0] * n[0] + sign * x[0] * n[1]]);
    }
    const { rows: [a, b, c], volume } = sides(solid(t)), [u, v, w] = lift(n), sign = volume < 0 ? -1 : 1;
    const turned = (i: 0 | 1 | 2) => sign * a[i] * u + sign * b[i] * v + sign * c[i] * w;
    return whole([turned(0), turned(1), turned(2)]);
  }

  function rotation(t: Transform): Transform {
    if (isFlat(t)) {
      const x = unit(t.x) ?? unit([t.y[1], -t.y[0]]) ?? [1, 0];
      return plane(x, [-x[1], x[0]], [0, 0]);
    }
    const x = unit(t.x) ?? unit(cross(t.y, t.z)) ?? [1, 0, 0];
    const across = (v: Vector3) => unit(plus(v, x, -dot(v, x)));
    const y = across(t.y) ?? across(cross(t.z, x)) ?? across([0, 1, 0]) ?? [0, 0, 1];
    return space(x, y, cross(x, y), [0, 0, 0]);
  }

  function matrix(t: Transform) {
    const { x, y, z, origin } = solid(t);
    return [...x, 0, ...y, 0, ...z, 0, ...origin, 1];
  }

  const identity = (dimensions: 2 | 3) => from(dimensions === 3 ? { rotation: [0, 0, 0] } : {});
  return Object.freeze({ identity, axes, from, join, inverse, solid, point, direction, normal, rotation, matrix }) as Transforms;
})();

export const light = (() => {
  const linear = (c: number) => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  const display = (c: number) => c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
  return Object.freeze({
    linear, display, bytes: Float32Array.from({ length: 256 }, (_, n) => linear(n / 255)),
    brightness: (r: number, g: number, b: number) => (2126 * r + 7152 * g + 722 * b) / 10000,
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

const media = <K extends keyof Media>(name: K) => ((...given: unknown[]) => Reflect.get(globalThis, Symbol.for("gemma.media"))[name](...given)) as Media[K];

export const createTexture = media("createTexture");
export const createSound = media("createSound");
export const describeSound = media("describeSound");
export const createMesh = media("createMesh");
export const createPoints = media("createPoints");
export const readBuffer = media("readBuffer");
export const glance = media("glance");
export const mediaError = media("mediaError");
export const equalValues = media("equalValues");
export const withGaps = media("withGaps");
