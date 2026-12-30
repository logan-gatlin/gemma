export { measure, readings, type Pass } from "./r128.ts";
import { homedir } from "node:os";
import { isAbsolute, join } from "node:path";
import type { all } from "./index.ts";
import type { Box, Handler, Press, Pull, Sets, Shade } from "./face.ts";
import type { Color, Fields, Filled, Glance, Kind, Literal, Mesh, Monitor, Numbers, Picture, Placed, Points, Same, Shape, Size, Sound, Table, Transform, Transforms, ValueOf, Vector, Vector2, Vector3, Writing } from "./types.ts";

export type Planar = { readonly x: Vector2; readonly y: Vector2; readonly origin: Vector2; readonly z?: undefined };
export type Spatial = { readonly x: Vector3; readonly y: Vector3; readonly z: Vector3; readonly origin: Vector3 };

export function sentence(name: string): string {
  const words = (name === "in" ? "input" : name === "out" ? "output" : null) ??
    name.replace(/([a-z0-9])([A-Z])/g, "$1 $2").replace(/[_\s-]+/g, " ").trim().toLowerCase();
  return words.charAt(0).toUpperCase() + words.slice(1);
}

export const endings = {
  Images: ["jpg", "jpeg", "jfif", "png", "webp", "gif", "bmp", "exr", "hdr"],
  Films: ["mp4", "mov", "m4v", "mkv", "webm", "avi", "mts", "m2ts", "ts", "mpg", "mpeg", "mxf", "wmv", "flv", "ogv", "gif"],
  Sounds: ["wav", "flac", "mp3", "m4a", "aac", "ogg", "oga", "opus", "aiff", "aif", "caf", "mka", "webm", "mkv", "mp4", "mov"],
  Models: ["glb", "gltf", "obj", "stl", "ply"],
  Texts: ["txt", "csv", "tsv", "json", "geojson", "xml", "rss", "atom", "svg", "html", "htm", "md", "log", "srt", "vtt", "ics", "gpx", "kml", "yaml", "yml"],
};

export const escapeName = (name: string) => name.replaceAll("%", "%25").replaceAll("?", "%3F");
export const unescapeName = (name: string) => name.replace(/%3F/gi, "?").replaceAll("%25", "%");
export const fileName = (address: string) => /^file:\/\//i.test(address) ? process.getBuiltinModule("node:url").fileURLToPath(address) : unescapeName(address);
export const fileAddress = (name: string, folder = false) => {
  const path = (/^\s*[a-z]{2,}:/i.test(name) ? "./" : "") + escapeName(name);
  return folder && path && !path.endsWith("/") ? path + "/" : path;
};
export const addressName = (address: string) => unescapeName(address.slice(address.indexOf(":") + 1));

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
  darwin: () => join(process.env.HOME || homedir(), "Library", "Caches"),
  win32: () => process.env.LOCALAPPDATA || join(homedir(), "AppData", "Local"),
}, caches = places[process.platform] ?? (() => {
  const { XDG_CACHE_HOME: own = "" } = process.env;
  return isAbsolute(own) ? own : join(homedir(), ".cache");
});

export const cacheFolder = (...names: string[]) => join(process.env.GEMMA_LENT_CACHE || join(caches(), "gemma"), ...names);

export function plural(count: number, thing: string) {
  return `${count.toLocaleString("en")} ${thing}${count === 1 ? "" : "s"}`;
}

export function clock(seconds: number): string {
  return toolkit().clock(seconds);
}
export function asClock<T extends object>(options: T): T {
  return { ...options, [Symbol.for("gemma.clock")]: true };
}

export function momentOf(given: { readonly time?: number | null }) {
  return given.time === undefined ? elapsed() : given.time;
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

export function rises(given: Table<unknown>, last: Table<unknown>, name: string) {
  const before = last[name];
  return given[name] === true && before === false && !reconnected(name);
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

export const clamp = (n: number, low = 0, high = 1) => Math.max(low, Math.min(high, n));
export function toward(from: number, to: number, share: number) {
  if (share === 1) return to;
  const span = to - from, value = from + span * share;
  if (Number.isFinite(value)) return value;
  const scaled = Number.isFinite(span) ? to + span * (share - 1) : (1 - share) * from + share * to;
  if (!Number.isFinite(scaled)) throw "The result is too large";
  return scaled;
}

export function fraction(value: number, from: number, to: number) {
  if (from === to) return 0;
  const part = value - from, span = to - from;
  return Number.isFinite(span) && Number.isFinite(part) ? part / span : (value / 2 - from / 2) / (to / 2 - from / 2);
}

export function roundoff(a: number, b: number, sum: number) {
  return Math.abs(a) >= Math.abs(b) ? a - sum + b : b - sum + a;
}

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

export interface SoundFile { readonly stamp: number; readonly warning?: string; readonly rate: number; readonly frames: number; readonly seconds: number; readonly chunk: number; readonly guard: number; readonly shape: readonly number[] }
export interface Film extends Size { readonly seconds: number; show(seconds: number): Picture | null; ready(seconds: number): boolean }

export interface Paper { readonly sixteen: boolean; readonly ppi: number | null }

export interface Saver {
  readonly selected: boolean;
  readonly file: string | null;
  readonly playing: boolean;
  readonly seconds: number | null;
  readonly busy: boolean;
  readonly name: string | null;
  readonly saved: string | null;
  trigger(pressed: boolean, input: boolean | null | undefined, file: string, check: () => string | null): "start" | "stop" | null;
  start(path: string, argument?: string, audio?: boolean): void;
  picture(picture: Picture | null, paper?: Paper): void;
  sound(sound: Sound | null): void;
  text(words: string, end?: string, seal?: (seconds: number) => string): void;
  finish(): void;
}

export interface ServiceReply { readonly text: string | null; readonly waiting: boolean; readonly error: string | null }
export type ServiceCall = (signal: AbortSignal) => Promise<string>;

interface Indexed {
  readonly length: number;
  readonly gaps?: { readonly data: Float64Array; readonly width: number };
  take(rows: Uint32Array): readonly unknown[];
}

export interface MidiClock {
  readonly beats?: number;
  readonly duration?: number | null;
  readonly state: string;
  readonly error?: string;
  readonly events?: readonly { kind: "Start" | "Stop" | "Continue" | "Jump" | "Beat"; at: number; beats: number; pulse: boolean }[];
}

export type RecordFields = readonly (readonly [name: string, width: number])[];
export interface RecordSample { readonly start: number; readonly fields: RecordFields; readonly rows: readonly unknown[] }

type InputRow<N> = ReturnType<typeof all<N>>["inputs"] extends readonly (infer Row)[] ? Row : never;
type OutputRow<N> = ReturnType<typeof all<N>>["outputs"] extends readonly (infer Row)[] ? Row : never;

interface Tools {
  patiently<T>(work: () => T): T;
  reconnected(name: string): boolean;
  request(address: string, prepare?: () => ServiceCall, index?: number): ServiceReply;
  pixelsAs(image: Picture, format: "rgba8"): Uint8Array;
  glanceAmong(image: Picture, count: number): Glance | null;
  previewAmong(image: Picture, count: number): Picture;

  mediaIn(value: unknown, deep?: boolean): "texture" | "mesh" | "points" | "sound" | undefined;
  plot(): Curve | undefined;
  forward<T = unknown>(input: string): T;
  received<T>(output: string, value: T): T;
  column(input: string, field: string, type: "number"): readonly (number | null)[] | null;
  column(input: string, field: string, type: "string"): readonly (string | null)[] | null;
  column(input: string, field: string, type: "boolean"): readonly (boolean | null)[] | null;
  column(input: string, field: string, type?: "any"): readonly unknown[] | null;
  raw<T = never>(input: string, field?: string): { readonly data: Float64Array | T; readonly width: number } | null;
  mapColumn<N>(given: readonly InputRow<N>[], inputs: keyof InputRow<N> | readonly (keyof InputRow<N>)[], map: (shared: InputRow<N>) => { [K in keyof OutputRow<N>]: { readonly length: number } } | null): readonly OutputRow<N>[] | undefined;
  sendClock(device: string, schedule: { zero: number; duration: number; bar: number; phase: string } | null): void;
  midiClock(device: string): MidiClock | null;
  series(input: string): Float64Array | number | undefined;
  indexed(input: string): Indexed | null;
  recordPage(input: string): {
    readonly length: number;
    readonly fields: RecordFields;
    field(name: string, component?: number): unknown;
    items(name?: string, at?: number): readonly unknown[];
    read(start: number, count: number, fields: RecordFields): RecordSample | null;
  } | null;
  indices(rows: Uint32Array): readonly number[];
  mask(input: string): readonly (boolean | undefined)[] | null;
  diagram(value: object): void;
  diagram<T extends object>(): T | undefined;
  networks(port: number): readonly { readonly name: string; readonly address: string; readonly shut: boolean }[] | null;
  sendLights(index: number, messages: readonly Uint8Array[] | null): void;
  lightLevels(protocol: string, universe: number): { readonly levels: readonly number[]; readonly live: boolean; readonly error: string | null } | null;
  nodeId(): string;
  cabled(output: string): boolean;
  plugged(input: string): boolean;
  typeOf<T = Kind | Table<Kind | undefined> & { readonly type?: never }>(input: string): T | undefined;
  sourceTitle(input: string): string | undefined;
  speaker(device: string, block: Sound, index: number): void;
  soundKey(input: string): string;
  soundSpan(rate: number): { first: number; count: number; live: boolean; playing: boolean; empty: boolean; last?: boolean };
  soundFile(path: string, probe?: boolean, index?: number): (SoundFile & { readonly trouble?: string; ahead(index: number): void; window(index: number, probe?: boolean): Float32Array | null }) | null;
  openFilm(path: string, index?: number): Film | null;
  vectorFile(bytes: Uint8Array, signal: AbortSignal): Promise<unknown>;
  connection(address: string): number;
  elapsed(): number;
  exampleTime(): number | undefined;
  timeline(numerator: number, denominator: number, stop: number): number;
  deliver(batch: string, rows: readonly Table<unknown>[]): void;
  period(): number;
  simulated(): number;
  densityOfPage(): number;
  frameRate(): number;
  monitor(): string | undefined;
  exporting(): boolean;
  ticking(): boolean;
  soon(): void;
  saver(index?: number): Saver;
  recorded(): unknown;
  record(make: () => unknown): void;
  again(): boolean;
  runOnPress(): void;
  played(): number | undefined;
  kindOf(key: string): Kind | undefined;
  take(kind: Kind, value: unknown, path: string): unknown;
  response(every?: number): { readonly issue?: string; readonly charset?: string };
  warn(words: string): void;
  report(values: Table<unknown>): void;
  reported(): Table<unknown>;
  nodeError(): string | null;
  watchFile(path: string): readonly [file: string, stamp: string];
}
const tool = <K extends keyof Tools>(name: K) => ((...given: unknown[]) => Reflect.get(globalThis, Symbol.for("gemma.media"))[name](...given)) as Tools[K];
export const mediaIn = tool("mediaIn");
export const patiently = tool("patiently");
const reconnected = tool("reconnected");
export const request = tool("request");
export const pixelsAs = tool("pixelsAs");
export const glanceAmong = tool("glanceAmong");
export const previewAmong = tool("previewAmong");
const plot = tool("plot");
export const forward = tool("forward");
export const received = tool("received");
export const column = tool("column");
export const raw = tool("raw");
export const mapColumn = tool("mapColumn");
export const sendClock = tool("sendClock");
export const midiClock = tool("midiClock");
export const series = tool("series");
export const indexed = tool("indexed");
export const recordPage = tool("recordPage");
export const indices = tool("indices");
export const mask = tool("mask");
export const diagram = tool("diagram");
export const networks = tool("networks");
export const sendLights = tool("sendLights");
export const lightLevels = tool("lightLevels");
export const nodeId = tool("nodeId");
export const cabled = tool("cabled");
export const plugged = tool("plugged");
export const typeOf = tool("typeOf");
export const rowKeys = (group: string) => Object.keys(typeOf(group) ?? {});
export const sourceTitle = tool("sourceTitle");
export const speaker = tool("speaker");
export const soundKey = tool("soundKey");
export const soundSpan = tool("soundSpan");
export const soundFile = tool("soundFile");
export const openFilm = tool("openFilm");
export const vectorFile = tool("vectorFile");
export const connection = tool("connection");
export const elapsed = tool("elapsed");
export const exampleTime = tool("exampleTime");
export const timeline = tool("timeline");
export const deliver = tool("deliver");
export const period = tool("period");
export const simulated = tool("simulated");
export const monitor = tool("monitor");
export const densityOfPage = tool("densityOfPage");
export const frameRate = tool("frameRate");
export const exporting = tool("exporting");
export const ticking = tool("ticking");
export const soon = tool("soon");
export const saver = tool("saver");
export const recorded = tool("recorded");
export const record = tool("record");
export const again = tool("again");
export const runOnPress = tool("runOnPress");
export const played = tool("played");
export const kindOf = tool("kindOf");
export const take = tool("take");
export const playPress = (value: number | ((pull: Pull) => number | undefined)) => ({ [Symbol.for("gemma.play")]: value });

export function scrollPicture(box: Box, sets: Handler | Sets) {
  Reflect.get(box, Symbol.for("gemma.scroll")).call(box, sets);
}
export const response = tool("response");
export const warn = tool("warn");
export const report = tool("report");
export const reported = tool("reported");
export const nodeError = tool("nodeError");
export const stampOf = (about: { readonly mtimeMs: number; readonly ctimeMs: number; readonly size: number; readonly ino: number } | null | undefined) => about ? [about.mtimeMs, about.ctimeMs, about.size, about.ino].join() : "";
export const watched = tool("watchFile");
export const watchFile = (path: string) => watched(path)[0];

type Items<T> = T extends readonly (infer I)[] ? I : T extends Points<infer I> ? I : unknown;
export const kindsOf = (type?: Kind): readonly Kind[] => !type || type.literal === null ? [] : type.union?.flatMap(kindsOf) ?? [type];
export const oneOf = <T>(kinds: readonly Kind<T>[]) => kinds.length > 1 ? { type: "union", union: kinds } as unknown as Kind<T> : kinds[0];
const typed = <T>(shape: Shape) => shape as Kind<T>;

export function any() {
  return typed<unknown>({ type: "any" });
}
export function number(options: Pick<Shape, "min" | "max" | "unit" | "step" | "span"> = {}) {
  return typed<number>({ type: "number", ...options });
}
export function boolean(options: Pick<Shape, "names"> = {}) {
  return typed<boolean>({ type: "boolean", ...options });
}
export function string(options: Writing = {}) {
  return typed<string>({ type: "string", ...options });
}
export function texture() {
  return typed<Picture>({ type: "texture" });
}
export function sound() {
  return typed<Sound>({ type: "sound" });
}
export function mesh<C extends Table<Kind<number | readonly [number, ...number[]], false>>>(columns: C) {
  return meshOf(columns);
}
export function array<T>(items: Kind<T, false>, length?: number) {
  return typed<readonly T[]>({ type: "array", items, ...length !== undefined && { length } });
}
export function vector<N extends number>(length: N, options: Pick<Shape, "min" | "max" | "unit" | "step" | "names"> = {}) {
  return typed<Vector<N>>({ type: "vector", items: number(), length, ...options });
}
export function color() {
  return typed<Color>({ ...vector(4, { min: 0, max: 1 }), type: "color", name: "color" });
}
export function struct<F extends Table<Kind>>(fields: F, name?: string) {
  return typed<Fields<F>>({ type: "struct", fields, ...name !== undefined && { name } });
}
export function points<F extends Table<Kind>>(columns: F, name?: string, length?: number) {
  return typed<Points<Fields<F>>>({ ...array(struct(columns, name), length), type: "points" });
}
export function transform<N extends 2 | 3>(dimensions: N) {
  if (dimensions !== 2 && dimensions !== 3) throw RangeError("A transform has 2 or 3 dimensions");
  const names = ["x", "y", "z"].slice(0, dimensions);
  return typed<Transform<N>>({ ...struct(Object.fromEntries([...names, "origin"].map(name => [name, vector(dimensions)])), dimensions + "D transform"), type: "transform" });
}
export function optional<T>(type: Kind<T, false>): Kind<T | undefined, true> {
  return { ...typed<T | undefined>({ type: "optional" }), optional: type as Kind<Exclude<T, undefined>> };
}
export function union<K extends readonly Kind<unknown, false>[]>(...types: K) {
  return typed<ValueOf<K[number]>>({ type: "union", union: types });
}
export function choice<const T extends Literal>(...values: T[]) {
  return typed<T>({ type: "choice", union: values.map(value => literal(value)) });
}

export function meshOf<C extends Table<Kind>>(columns: C) {
  return { type: "mesh", mesh: columns } as unknown as Kind<Mesh<C>>;
}
const annotations = ["min", "max", "step", "unit", "span", "names", "rows", "language", "hint", "help", "address", "save"] as const;
export function agreed(a: Kind, b: Kind): Kind | undefined {
  if (a === b) return a;
  if (a.type !== b.type && !(a.union && b.union) || a.length !== b.length || a.name !== b.name || a.literal !== b.literal) return;
  const result = { ...a };
  for (const key of annotations) if (a[key] !== b[key] && (!Array.isArray(a[key]) || JSON.stringify(a[key]) !== JSON.stringify(b[key]))) delete result[key];
  if (result.type === "address" && result.address === undefined) return { type: "string" } as Kind;
  for (const key of ["items", "optional"] as const) {
    const left = a[key], right = b[key];
    if (!left && !right) continue;
    if (!left || !right || !(result[key] = agreed(left, right))) return;
  }
  for (const key of ["fields", "mesh"] as const) {
    const left = a[key], right = b[key];
    if (!left && !right) continue;
    if (!left || !right || Object.keys(left).length !== Object.keys(right).length) return;
    const fields = { ...left };
    for (const name of Object.keys(left)) {
      const type = Object.hasOwn(right, name) && agreed(left[name], right[name]);
      if (!type) return;
      fields[name] = type;
    }
    result[key] = fields;
  }
  if (a.union && b.union) {
    const other = b.union;
    if (a.union.length !== other.length) return;
    const union = a.union.map((kind, i) => agreed(kind, other[i]));
    if (!union.every(kind => kind !== undefined)) return;
    result.union = union;
    if (a.type !== b.type) result.type = "union";
  }
  return result;
}
export function distinct(kinds: readonly Kind[], combine = agreed) {
  const result: Kind[] = [];
  next: for (const kind of kinds) {
    for (const [i, known] of result.entries()) {
      const both = combine(known, kind);
      if (both) {
        result[i] = both;
        continue next;
      }
    }
    result.push(kind);
  }
  return result;
}
export const isList = (type?: Kind) => kindsOf(type).some(({ type }) => type === "array" || type === "points");
export function itemOf<T>(type?: Kind<T>) {
  const items = kindsOf(type).flatMap(({ items }) => kindsOf(items));
  return (items.length && !items.some(({ type }) => type === "any") ? oneOf(distinct(items)) : { type: "any" }) as Kind<Items<T>>;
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
export type Rows = { [i: number]: number };
type Tuple = Numbers | [];
export interface Vectors {
  plus<V extends Tuple>(a: V, b: Numbers, share?: number): Same<V>;
  minus<V extends Tuple>(a: V, b: Numbers): Same<V>;
  times<V extends Tuple>(a: V, share: number): Same<V>;
  mix<V extends Tuple>(a: V, b: Numbers, share: number): Same<V>;
  dot(a: Numbers, b: Numbers): number;
  cross(a: Vector3, b: Vector3): Vector3;
  unit<V extends Tuple>(v: V): Same<V> | null;
}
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

export interface Spaces {
  identity<N extends 2 | 3>(dimensions: N): Transform<N>;
  axes(x: number, y: number, z: number): Float64Array;
  axes<T extends Rows>(x: number, y: number, z: number, into: T): T;
  solid(t: Transform): Transform<3>;
  point(t: Transform<2>, p: Vector2): Vector2;
  point(t: Transform, p: Vector3): Vector3;
  point(t: Transform<3>, p: Vector2 | Vector3): Vector3;
  point(t: Transform, p: Vector2 | Vector3): Vector2 | Vector3;
  direction(t: Transform<2>, v: Vector2): Vector2;
  direction(t: Transform, v: Vector3): Vector3;
  direction(t: Transform<3>, v: Vector2 | Vector3): Vector3;
  direction(t: Transform, v: Vector2 | Vector3): Vector2 | Vector3;
  normal(t: Transform<2>, n: Vector2): Vector2;
  normal(t: Transform, n: Vector3): Vector3;
  normal(t: Transform<3>, n: Vector2 | Vector3): Vector3;
  normal(t: Transform, n: Vector2 | Vector3): Vector2 | Vector3;
  rotation<N extends 2 | 3>(t: Transform<N>): Transform<N>;
  matrix(t: Transform): number[];
}
export const { transforms, spaces } = (() => {
  const { plus, dot, cross, unit } = vectors;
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
      const frame = plane([c * across, s * across], [-s * up, c * up], position), held = level(frame, pivot);
      return { ...frame, origin: clean([position[0] + pivot[0] - held[0], position[1] + pivot[1] - held[1]] as Vector2) };
    }
    const [a, b, c, d, e, f, g, h, i] = typeof rotation === "number" ? axes(0, 0, rotation) : axes(...rotation), p = lift(position), v = lift(pivot);
    const [across, up, out = 1] = typeof scale === "number" ? [scale, scale, scale] : scale;
    const frame = space([a * across, b * across, c * across], [d * up, e * up, f * up], [g * out, h * out, i * out], p), held = deep(frame, v);
    return { ...frame, origin: clean([p[0] + v[0] - held[0], p[1] + v[1] - held[1], p[2] + v[2] - held[2]] as Vector3) };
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
  return {
    transforms: Object.freeze({ from, join, inverse }) as Transforms,
    spaces: Object.freeze({ identity, axes, solid, point, direction, normal, rotation, matrix }) as Spaces,
  };
})();

export function clipboard<T extends Writing>(options: T, pieces: readonly { readonly text: string; readonly blank?: "open" | "filled" }[]): T {
  return { ...options, [Symbol.for("gemma.clipboard")]: pieces };
}

export function cellEdit(pull: Pull): { readonly path: readonly (string | number)[]; readonly text: string; readonly gesture: "type" | "drag" | "paste" | "go" } {
  return Reflect.get(pull, Symbol.for("gemma.cell"));
}

export const internal = Symbol.for("gemma.inner");

export function literal<const T extends Literal>(value: T) {
  return { type: "literal", literal: value } as unknown as Kind<T>;
}

export function equalValues(a: unknown, b: unknown): boolean {
  return Reflect.get(globalThis, Symbol.for("gemma.media")).equalValues(a, b);
}

const toolkit = () => Reflect.get(globalThis, Symbol.for("gemma.ui"));

export function withoutChoice(value: Literal): Writing {
  return { [Symbol.for("gemma.omit")]: value };
}

export function withFallback<T extends object>(value: Literal, options: T): T {
  return { ...options, [Symbol.for("gemma.fallback")]: value };
}

export function filePicker({ endings, refresh, ...options }: Writing & { readonly endings?: readonly string[]; readonly refresh?: boolean }) {
  return { ...options, [Symbol.for("gemma.picker")]: { endings, refresh } };
}

export function wish(width: number, height: number, face: () => Box, waits: boolean) {
  toolkit().wish(width, height, face, waits);
}

export function busy(): boolean {
  return toolkit().busy();
}

export function stays(key: string, value: number, low: number, high: number): boolean {
  return toolkit().stays(key, value, low, high);
}

export function grid(p: object, left: number, top: number, right: number, bottom: number, columns?: number, rows?: number) {
  toolkit().grid(p, left, top, right, bottom, columns, rows);
}

export function controlDrag(names: string | readonly string[], drag: Handler): Handler {
  return Object.assign((event: Pull) => drag(event), { [Symbol.for("gemma.controls")]: typeof names === "string" ? [names] : names });
}

export function loose(...names: readonly string[]): number {
  return toolkit().loose(names);
}

export function recordKey(port: string, x: number, y: number, on: boolean, down: boolean, press?: (held: boolean) => void): Box {
  return toolkit().recordKey(port, x, y, on, down, press);
}

export function runKey(port: "start" | "reset", down: boolean, width: number, press?: (held: boolean) => void): Box {
  return toolkit().runKey(port, down, width, press);
}

export const resetKey = (down?: boolean | null) => ({
  size: 23, cursor: "pointer", fill: down ? "down" : "key", onDrag: ({ held }: Pull) => ({ reset: held }),
} as const);

export function windows(): { readonly monitors: readonly Monitor[]; readonly open: string | null } {
  return toolkit().windows();
}

export function windowPress(binding: string, monitor: string): Press {
  return toolkit().press("window", { binding, monitor });
}

export function channelPress(binding: string): Press {
  return toolkit().press("channel", { binding });
}

export function sendLamp(control?: string): Box {
  return toolkit().sendLamp(control);
}

export function learnPress(binding: string, wish: { readonly part?: string; readonly device?: string } = {}): Press {
  return toolkit().press("learn", { binding, wish });
}

export function palette(name: string, color: Color | null, binding: string, change: (color: Color) => unknown): Press {
  return toolkit().palette(name, color, binding, change);
}

export function readHex(text: string): Color {
  return toolkit().readHex(text);
}

export const isRecord = (value: unknown): value is Record<string, unknown> => !!value && typeof value === "object" && !Array.isArray(value) && !mediaIn(value, false) && !ArrayBuffer.isView(value);
export const isColor = (value: unknown): value is Color => Array.isArray(value) && value.length === 4 && value.every(Number.isFinite);
export const isShade = (value: unknown) => isColor(value) && value.every(part => part >= 0 && part <= 1);

export const shades = (() => {
  function from(value: unknown): Color | null {
    if (!Array.isArray(value) || value.length !== 3 && value.length !== 4) return null;
    for (let i = 0; i < value.length; i++) if (!Number.isFinite(value[i])) return null;
    return value.length === 3 ? [value[0], value[1], value[2], 1] : value as unknown as Color;
  }

  function split([r, g, b]: Color): Shade {
    const value = Math.max(r, g, b), range = value - Math.min(r, g, b);
    if (!range) return { hue: 0, saturation: 0, value };
    const sector = value === r ? (g - b) / range : value === g ? 2 + (b - r) / range : 4 + (r - g) / range;
    return { hue: (sector + 6) % 6 / 6, saturation: range / value, value };
  }

  function join({ hue, saturation, value }: Shade, alpha = 1): Color {
    const turn = hue - Math.floor(hue);
    const channel = (offset: number) => {
      const k = (turn * 6 + offset) % 6;
      return value * (1 - saturation * Math.max(0, Math.min(1, k, 4 - k)));
    };
    return [channel(5), channel(3), channel(1), alpha];
  }

  function read(text: string, alpha = 1): Color {
    const digits = text.trim().replace(/^#/, "");
    if (!/^([0-9a-f]{3,4}|[0-9a-f]{6}|[0-9a-f]{8})$/i.test(digits)) throw "Enter a color such as #F80 or #FF8800.";
    const size = digits.length < 6 ? 1 : 2, [r, g, b, a] = Array.from(digits.matchAll(RegExp(`.{${size}}`, "g")), ([part]) => parseInt(part.repeat(3 - size), 16) / 255);
    return [r, g, b, a ?? alpha];
  }
  const picked = (pull: Pull) => from(Reflect.get(pull, Symbol.for("gemma.picked")));
  return { from, split, join, read, picked };
})();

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
