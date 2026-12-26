import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";
import type { Filled, Kind, Numbers, Points, Port, Same, Table, Vector3, Vectors } from "./types.ts";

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

type Clocked = { readonly inputs: { readonly time?: number | null } } | { readonly ports: { readonly time: Port<number> } };
export function momentOf(context: Clocked) {
  if ("ports" in context) return context.ports.time.connected ? context.ports.time.value : performance.now() / 1000;
  return context.inputs.time === undefined ? performance.now() / 1000 : context.inputs.time;
}
export function wrapped(position: number, length: number): number;
export function wrapped(position: number | null, length: number | null, loop?: boolean | null): number | null;
export function wrapped(position: number | null, length: number | null, loop: boolean | null = true) {
  if (position === null || loop === null) return null;
  if (!loop || !length || length < 0) return position;
  const rest = position % length;
  return rest < 0 ? rest + length : rest;
}

export const keysOf = <T extends object>(table: T) => Object.keys(table) as (keyof T & string)[];

export function filled<T extends object, K extends keyof T = keyof T>(values: T, ...names: readonly K[]): values is Filled<T, K> {
  return !(names.length ? names.map(name => values[name]) : Object.values(values)).some(value => value === null);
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

type Items<T> = T extends readonly (infer I)[] ? I : T extends Points<infer I> ? I : unknown;
export const kindsOf = (type?: Kind): readonly Kind[] => !type || type.literal === null ? [] : type.union?.flatMap(kindsOf) ?? [type];
export const oneOf = <T>(kinds: readonly Kind<T>[]) => kinds.length > 1 ? { type: "union", union: kinds } as unknown as Kind<T> : kinds[0];
export const isList = (type?: Kind) => kindsOf(type).some(({ type }) => type === "array" || type === "points");
export function itemOf<T>(type?: Kind<T>) {
  const items = kindsOf(type).flatMap(({ items }) => kindsOf(items)), apart = new Map(items.map(item => [JSON.stringify(item), item]));
  return (items.length && !items.some(({ type }) => type === "any") ? oneOf([...apart.values()]) : { type: "any" }) as Kind<Items<T>>;
}
export function lengthOf(type?: Kind) {
  const [length, ...others] = new Set(kindsOf(type).map(({ length }) => length));
  return others.length ? undefined : length;
}
export const inWords = (type: Kind, form = "one") => "\ue000" + JSON.stringify({ [form]: type }) + "\ue001";

type Long = { readonly length: number };
export function mustMatch(names: readonly [string, string], a: Long, b: Long) {
  if (a.length !== b.length) throw `${names[0]} has ${plural(a.length, "item")}, but ${names[1]} has ${b.length.toLocaleString("en")}`;
}
export function atMost(count: number, most: number, things: string) {
  if (count > most) throw `At most ${most.toLocaleString("en")} ${things} work, not ${count.toLocaleString("en")}`;
}

export const each = <V extends Numbers>(v: V, change: (n: number, i: number) => number) => v.map(change) as Same<V>;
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
