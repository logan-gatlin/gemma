import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";
import type { Filled, Kind, Numbers, Picture, Points, Port, Remembered, Same, Size, Sound, Table, Vector3, Vectors, Writing } from "./types.ts";

export const endings = {
  Images: ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "exr", "hdr"],
  Films: ["mp4", "mov", "m4v", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "mxf", "wmv", "flv", "ogv", "gif"],
  Sounds: ["wav", "flac", "mp3", "m4a", "aac", "ogg", "oga", "opus", "aiff", "aif", "caf", "mka", "webm", "mkv", "mp4", "mov"],
  Models: ["glb", "gltf", "obj", "stl", "ply"],
  Texts: ["txt", "csv", "tsv", "json", "geojson", "xml", "rss", "atom", "svg", "html", "htm", "md", "log", "srt", "vtt", "ics", "gpx", "kml", "yaml", "yml"],
};

const familiar: Table<string> = { "image/*": "Images", "video/*": "Films", "audio/*": "Sounds", "model/*": "Models", "text/*": "Texts" };
export function fileFilters(address: string) {
  const found = new Map<string, readonly string[]>();
  for (const name of address.split(",").map(name => name.trim())) {
    if (Object.hasOwn(familiar, name)) found.set(familiar[name], (endings as Table<readonly string[]>)[familiar[name]]);
    else if (name.startsWith(".")) found.set("Files", [...found.get("Files") ?? [], name.slice(1)]);
  }
  return [...found];
}

const refused = (what: string) => `Gemma may not read this ${what}`, faults: Table<(what: string) => string> = {
  ENOENT: what => `There is no such ${what}`, EACCES: refused, EPERM: refused,
  EISDIR: () => "This is a folder, not a file", ENOTDIR: () => "This is a file, not a folder",
};
export function fileFault(error: unknown, path: string, what = "file") {
  const { code = "", message = String(error) } = typeof error === "object" && error ? error as Partial<NodeJS.ErrnoException> : {};
  if (code === "ENOTEXPORTED") return message;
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

type Clocked = { readonly time?: number | null } | { readonly ports: { readonly time: Port<number> } };
export function momentOf(given: Clocked) {
  if ("ports" in given) return given.ports.time.connected ? given.ports.time.value : performance.now() / 1000;
  return given.time === undefined ? performance.now() / 1000 : given.time;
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

type Dense<T> = T extends readonly (infer Item)[] ? number extends T["length"] ? readonly Dense<Exclude<Item, null>>[] : T : T extends Table<unknown> ? { [K in keyof T]: Dense<T[K]> } : T;
const complete = new WeakSet<object>();
export function dense<T>(value: T): Dense<T> {
  if (value && typeof value === "object" && !complete.has(value) && !ArrayBuffer.isView(value)) {
    if (Array.isArray(value) && value.includes(null)) throw "This list needs a value in every place";
    for (const item of Array.isArray(value) ? value : Object.values(value)) dense(item);
    if (Object.isFrozen(value)) complete.add(value);
  }
  return value as Dense<T>;
}

export function filled<T extends object, K extends keyof T = keyof T>(values: T, ...names: readonly K[]): values is Filled<T, K> {
  return !(names.length ? names.map(name => values[name]) : Object.values(values)).some(value => value === null);
}

const traceSpan = 4;
export interface Curve { points?: readonly (readonly [at: number, input: unknown, output: unknown])[]; now?: number }
export function traced(input?: unknown, output?: unknown, rate?: number) {
  const curve = plot();
  if (!curve) return;
  const { points = [], now = 0 } = curve;
  if (output === undefined && !(points.length && now - points[points.length - 1][0] < traceSpan)) return;
  const at = curve.now = performance.now() / 1000;
  if (output === undefined || rate && Math.floor(at * rate + 1e-9) === Math.floor(now * rate + 1e-9)) return;
  let first = Math.max(0, points.length - 511);
  while (first + 1 < points.length && points[first + 1][0] <= at - traceSpan) first++;
  curve.points = [...points.slice(first), [at, input, output]];
}
export const traceOf = ({ curve }: Remembered): Required<Curve> & { readonly span: number } => ({ points: curve?.points ?? [], now: curve?.now ?? 0, span: traceSpan });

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

export interface SoundFile { readonly seconds: number; readonly shape: readonly number[] }
export interface Film extends Size { readonly seconds: number; show(seconds: number): Picture | null }
export interface Live extends Size { readonly picture: Picture }
export interface Heard { readonly rate: number; readonly samples: Float32Array }

export interface Saver {
  readonly playing: boolean;
  readonly seconds: number | null;
  readonly busy: boolean;
  readonly refused: boolean;
  readonly name: string | null;
  readonly saved: string | null;
  turned<T>(name: string, value: T): T | null;
  start(path: string, setting?: string): void;
  picture(picture: Picture | null): void;
  sound(sound: Sound | null): void;
  text(words: string, end?: string): void;
  finish(): void;
  complain(words: string | null): void;
}

interface Tools {
  plot(): Curve | undefined;
  forward<T = unknown>(input: string): T;
  column(input: string, field: string, type: "number"): readonly (number | null)[] | null;
  column(input: string, field: string, type: "string"): readonly (string | null)[] | null;
  column(input: string, field: string, type: "boolean"): readonly (boolean | null)[] | null;
  column(input: string, field: string, type?: "any"): readonly unknown[] | null;
  listen(sound: Sound): Heard;
  listen(sound: Sound | null): Heard | null;
  openSound(path: string): SoundFile | null;
  openFilm(path: string): Film | null;
  openLive(device: string): Live | null;
  exporting(): boolean;
  play(sound: Sound | null, device?: string | null): void;
  drive(control: string, value: unknown): void;
  saver(): Saver;
  recorded(): unknown;
  record(make: () => unknown): void;
  arrived(): Remembered | null;
  signal(): AbortSignal;
  again(): boolean;
  report(values: Table<unknown>): void;
  watchFile(path: string): string;
  againIn(seconds: number): void;
  warn(words: string): void;
}
const tool = <K extends keyof Tools>(name: K) => ((...given: unknown[]) => Reflect.get(globalThis, Symbol.for("gemma.media"))[name](...given)) as Tools[K];
const plot = tool("plot");
export const forward = tool("forward");
export const column = tool("column");
export const listen = tool("listen");
export const openSound = tool("openSound");
export const openFilm = tool("openFilm");
export const openLive = tool("openLive");
export const exporting = tool("exporting");
export const play = tool("play");
export const drive = tool("drive");
export const saver = tool("saver");
export const recorded = tool("recorded");
export const record = tool("record");
export const arrived = tool("arrived");
export const signal = tool("signal");
export const again = tool("again");
export const report = tool("report");
export const watchFile = tool("watchFile");
export const againIn = tool("againIn");
export const warn = tool("warn");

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

export function clipboard<T extends Writing>(options: T, pieces: readonly { readonly text: string; readonly blank?: "open" | "filled" }[]): T {
  return { ...options, [Symbol.for("gemma.clipboard")]: pieces };
}

export const keyboard = (() => {
  const names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"], least = 21, most = 108, rim = 2, high = 42, short = 26;
  const places = [0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6];
  const keys = Array.from({ length: most - least + 1 }, (_, i) => {
    const pitch = least + i, step = pitch % 12;
    return { pitch, black: names[step].length > 1, at: Math.floor(pitch / 12) * 7 + places[step] - 12 };
  });
  const whites = keys.filter(key => !key.black), half = 0.35, keyWidth = (width: number) => (width - 2 * rim) / whites.length;

  const noteName = (pitch: number) => names[(pitch % 12 + 12) % 12] + (Math.floor(pitch / 12) - 1);

  const keyAt = (x: number, y: number, width: number) => {
    const at = (x - rim) / keyWidth(width);
    const black = y < short ? keys.find(key => key.black && Math.abs(key.at - at) < half) : undefined;
    return (black ?? whites[Math.max(0, Math.min(whites.length - 1, Math.floor(at)))]).pitch;
  };

  return { keys, least, most, rim, high, short, half, keyWidth, noteName, keyAt };
})();
export const { keyAt, noteName } = keyboard;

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
