import type { Press, Part } from "./face.ts";

declare const holds: unique symbol;

export type Table<T> = Readonly<Record<string, T>>;
export type Literal = string | number | boolean | null;
type Flat<T> = { [K in keyof T]: T[K] };
type If<Flag, T> = Flag extends true ? T : unknown;

export type Word = "any" | "number" | "boolean" | "string" | "address" | "sound" | "texture" | "mesh" | "array" | "vector" | "color" | "points" | "struct" | "transform" | "path" | "drawing" | "optional" | "union" | "choice" | "literal";
export interface Range { readonly min?: number; readonly max?: number; readonly step?: number; readonly unit?: string }
export interface Writing { readonly rows?: number; readonly language?: "javascript" | "json" | "wgsl"; readonly hint?: string; readonly help?: readonly (readonly [string, string])[] }
type Digit = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;
export interface Shape extends Range, Writing {
  readonly [row: `${string}${Digit}`]: Kind | undefined;
  readonly type: Word;
  readonly items?: Kind;
  readonly length?: number;
  readonly fields?: Table<Kind>;
  readonly name?: string;
  readonly mesh?: Table<Kind>;
  readonly optional?: Kind;
  readonly union?: readonly Kind[];
  readonly literal?: Literal;
  readonly names?: readonly string[];
  readonly span?: Vector2;
  readonly address?: string;
  readonly save?: boolean;
}
export type Kind<T = unknown> = Shape & { readonly [holds]: T };
export type ValueOf<K> = K extends { readonly [holds]: infer T } ? T : never;
type Missing<K> = K extends { readonly optional: Kind } ? true : unknown extends ValueOf<K> ? false : undefined extends ValueOf<K> ? true : false;
export type Fields<F> = Flat<
  & { readonly [K in keyof F as Missing<F[K]> extends true ? never : K]: ValueOf<F[K]> }
  & { readonly [K in keyof F as Missing<F[K]> extends true ? K : never]?: Exclude<ValueOf<F[K]>, undefined> }
>;

export type Numbers = readonly number[];
export type Same<V> = { readonly [K in keyof V]: number };
export type Rows = { [i: number]: number };
export type Vector2 = readonly [number, number];
export type Vector3 = readonly [number, number, number];
export type Vector4 = readonly [number, number, number, number];
export type Color = readonly [number, number, number, number?];
type Row<N extends number, T extends readonly number[] = []> = T["length"] extends N ? T : Row<N, readonly [...T, number]>;
export type Vector<N extends number> = number extends N ? readonly number[] : N extends N ? Row<N> : never;

export type Transform<N extends 2 | 3 = 2 | 3> = N extends 2
  ? { readonly x: Vector2; readonly y: Vector2; readonly origin: Vector2; readonly z?: undefined }
  : { readonly x: Vector3; readonly y: Vector3; readonly z: Vector3; readonly origin: Vector3 };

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
interface Laid { readonly position?: Vector2; readonly rotation?: number; readonly scale?: number | Vector2; readonly pivot?: Vector2 }
export interface Placed { readonly position?: Vector2 | Vector3; readonly rotation?: number | Vector3; readonly scale?: number | Vector2 | Vector3; readonly pivot?: Vector2 | Vector3 }
export interface Transforms {
  identity<N extends 2 | 3>(dimensions: N): Transform<N>;
  axes(x: number, y: number, z: number): Float64Array;
  axes<T extends Rows>(x: number, y: number, z: number, into: T): T;
  from(place?: Laid): Transform<2>;
  from(place: Placed & ({ readonly position: Vector3 } | { readonly rotation: Vector3 } | { readonly scale: Vector3 } | { readonly pivot: Vector3 })): Transform<3>;
  from(place: Placed): Transform;
  join(parent: Transform<2>, child: Transform<2>): Transform<2>;
  join(parent: Transform<3>, child: Transform): Transform<3>;
  join(parent: Transform, child: Transform<3>): Transform<3>;
  join(parent: Transform, child: Transform): Transform;
  inverse<N extends 2 | 3>(t: Transform<N>): Transform<N> | null;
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

export interface Samples { rgba8: Uint8Array; rgba16f: Float16Array; r8: Uint8Array; r32f: Float32Array; rg32f: Float32Array }
export type Format = keyof Samples;
export interface Size { readonly width: number; readonly height: number }
export interface Picture { readonly texture: Size & { readonly format: Format }; readonly resourceId: number }
export type Bounds = readonly [Vector2, Vector2, Vector2];
interface Patch {
  readonly id: number; readonly name: string; readonly size: Vector2; readonly corners: readonly Vector2[];
  readonly neighbors: readonly ({ readonly face: number; readonly edge: number } | null)[];
}
export interface Mesh {
  readonly mesh: Table<Kind>;
  readonly vertices: number;
  readonly faces: readonly Patch[];
  readonly box?: Bounds;
  readonly closed?: boolean;
  readonly resourceId: number;
}
export interface Points<T = unknown> {
  readonly points: { readonly [K in keyof T]: Kind<T[K]> };
  readonly columns: { readonly [K in keyof T]: object };
  readonly length: number;
  readonly box?: Bounds;
}
export interface Sound { readonly sound: string; readonly voice: string }

type One = Sound | readonly Sound[];
type Sounds = Sound | null | readonly (Sound | null)[];
type Level = number | null;
export interface SoundOptions {
  tone: { readonly tone: "sine" | "triangle" | "saw" | "square"; readonly frequency: Level };
  noise: {};
  clip: { readonly file: string; readonly position: Level; readonly loop?: boolean };
  input: { readonly device: string };
  mix: { readonly from: Sounds; readonly levels?: readonly Level[] };
  product: { readonly from: Sounds };
  filter: { readonly from: One; readonly pass: "low" | "high" | "band" | "notch"; readonly frequency: Level; readonly resonance: Level };
  echo: { readonly from: One; readonly time: Level; readonly feedback: Level };
  room: { readonly from: One; readonly size: Level; readonly duration: Level };
  pan: { readonly from: One; readonly position: Level };
}
type Planned<O> = { readonly [K in keyof O]-?: K extends "from" ? readonly Plan[] : K extends "loop" ? boolean | null : O[K] };
export type Plan = { [K in keyof SoundOptions]: { readonly kind: K } & Planned<SoundOptions[K]> & (K extends "clip" ? { readonly seconds: number | null } : unknown) }[keyof SoundOptions];

type Column<T> = [Exclude<T, undefined>] extends [string] ? string[] : [Exclude<T, undefined>] extends [boolean] ? boolean[] : Float64Array;
export interface Media {
  createTexture<F extends Format = "rgba8">(size: Size & { readonly format?: F }, samples: Samples[F] | Numbers | (() => Samples[F]), preview?: (picture: Picture) => Picture): Picture;
  createSound<K extends keyof SoundOptions>(kind: K, options?: SoundOptions[K] & { readonly key?: string }): Sound;
  describeSound(sound: Sound): Plan;
  createMesh(attributes: Table<Kind>, columns: Table<Numbers | Float32Array>, vertices?: number, options?: { readonly faces?: readonly Patch[]; readonly box?: Bounds; readonly closed?: boolean }): Mesh;
  createPoints<F extends Table<Kind>>(attributes: F, columns: { readonly [K in keyof F]: Numbers | Float32Array | Float64Array | readonly string[] | readonly boolean[] }, length?: number, options?: { readonly box?: Bounds }): Points<Fields<F>>;
  readBuffer(value: Picture): Uint8Array;
  readBuffer<F extends Format>(value: Picture, format: F): Samples[F];
  readBuffer(value: Mesh, name: string): Float32Array;
  readBuffer(value: Mesh, names: readonly string[]): Float32Array[];
  readBuffer<T, K extends keyof T>(value: Points<T>, name: K): Column<T[K]>;
  glance(picture: Picture): Glance<"rgba8">;
  glance<F extends Format>(picture: Picture, format: F): Glance<F>;
  mediaError(picture: Picture): string | null;
  equalValues(a: unknown, b: unknown): boolean;
  typeOf(input: string): unknown;
  withGaps<T>(list: readonly (T | null)[]): readonly T[];
  read(address: "pointer:"): { readonly x: number; readonly y: number; readonly down: boolean; readonly wheel: number; readonly width: number; readonly height: number } | null;
  read(address: "key:"): readonly string[] | null;
  read(address: "screen:"): readonly { readonly name: string; readonly x: number; readonly y: number; readonly width: number; readonly height: number }[] | null;
  read(address: `pad:${string}`): { readonly axes: readonly number[]; readonly buttons: readonly { readonly pressed: boolean; readonly touched: boolean; readonly value: number }[] } | null;
  read(address: `${"camera" | "screen" | "window"}:${string}`): Picture | null;
  read(address: `${"midi" | "udp"}:${string}`): readonly Uint8Array[] | null;
  read(address: `${"ws" | "wss"}://${string}`): readonly (string | Uint8Array)[] | null;
  read(address: `${"http" | "https"}://${string}` | `serial:${string}`): Buffer | null;
  read(address: `${string}/`): readonly string[] | null;
  read<T = Buffer>(address: string): T | null;
  write(address: string, value: string | Uint8Array | readonly (string | Uint8Array)[] | Picture | null): boolean;
  keep<T>(name: string, value: T): T;
  keep<T = unknown>(name: string): T | null;
  download(address: string): Promise<string>;
}
export interface Glance<F extends Format> extends Size { readonly format: F; readonly data: Samples[F] }

export interface SoundFile { readonly seconds: number; readonly shape: readonly number[] }
export interface Film extends Size { readonly seconds: number; show(seconds: number): Picture | null }
export interface Live extends Size { readonly picture: Picture }
export interface Heard { readonly rate: number; readonly samples: Float32Array }

export interface Door<Sent, Taken> {
  onmessage: ((event: { readonly data: Taken }) => void) | null;
  postMessage(message: Sent, given?: readonly object[]): void;
  addEventListener(event: "close", heard: () => void): void;
}

interface Said<T> { readonly label?: string; check?(value: T): void | Promise<void> }
export interface Input<T = unknown, V = unknown> extends Said<T> { readonly input: Kind<T>; readonly value: V; readonly words: string }
export interface Output<T = unknown> { readonly output: Kind<T> | undefined; readonly words: string; readonly label?: string }
export interface Setting<T = unknown, V = unknown> extends Said<T> { readonly setting: Kind<T>; readonly value: V; readonly words: string }
export type Group<P = Input | Kind> = (i: number, count: number) => P;
export type Inputs = Table<Input | Kind | Group | undefined>;
export type Outputs = Table<Output | Kind | undefined>;
export type Settings = Table<Setting | Kind | undefined>;

type Of<I, K> = string extends keyof I ? Inputs extends I ? never : K : K;
type Many = (i: number, count: number) => unknown;
type Given<P> = [P] extends [undefined] ? unknown : P extends Many ? Given<ReturnType<P>> : P extends Input<infer T> ? T : P extends Output<infer T> ? T : P extends Setting<infer T> ? T : ValueOf<P>;
type Each<P, One, All> = P extends undefined ? undefined : P extends Many ? All : One;
type Name<I> = Of<I, true> extends never ? never : { [K in keyof I & string]: I[K] extends Many ? `${K}${number}` : K }[keyof I & string];
export type Values<I> = { readonly [K in keyof I as Of<I, K>]: Each<I[K], Given<I[K]> | null, readonly (Given<I[K]> | null)[]> };
export type Filled<T, K extends keyof T = keyof T> = T & { readonly [N in K]: Exclude<T[N], null> };
export type Names<I> = { readonly [K in keyof I as I[K] extends Many ? Of<I, K> : never]: readonly `${K & string}${number}`[] };
type Own<T, V> = Exclude<T, undefined> | (null extends V ? null : never);
type Free<T> = unknown extends T ? false : undefined extends T ? true : false;
type Holds<P> = P extends Many ? false : P extends Input<infer T, infer V> ? null extends V ? Free<T> : true : Free<ValueOf<P>>;
type Hold<P> = P extends Input<infer T, infer V> ? Own<T, V> : Own<ValueOf<P>, null>;
type Held<I> = { readonly [K in keyof I as Holds<Exclude<I[K], undefined>> extends true ? Of<I, K> : never]-?: Hold<Exclude<I[K], undefined>> };
type Results<O> = { readonly [K in keyof O]: Given<O[K]> | null };
type Loose<T> = T extends Points<infer Item> ? T | readonly Item[] : T;
export type Made<O> = { readonly [K in keyof O]: Loose<Given<O[K]>> | null } | null;

export type Wave = "transmits" | "receives";
type Chosen<S, W extends Wave> = { readonly [K in W]: string | null } & { readonly [K in keyof S]: S[K] extends Setting<infer T, infer V> ? Own<T, V> : Own<ValueOf<S[K]>, null> };
export type Config<S, I, W extends Wave = never> = Flat<Chosen<S, W> & Held<I>>;

export interface Types { readonly state?: unknown; readonly report?: unknown; readonly data?: Table<unknown> }
type Typed<T, K extends keyof Types> = K extends keyof T ? T[K] : unknown;

interface Facts<C, I> {
  readonly config: C;
  readonly names: Names<I>;
  readonly connected: readonly Name<I>[];
}

interface Always<C, I, O, T> extends Facts<C, I> {
  readonly inputs: Values<I>;
  readonly exporting: boolean;
  readonly arrived: Made<O>;
  readonly signal: AbortSignal;
  readonly again: boolean;
  forward<K extends Name<I>>(input: K): K extends keyof I ? Given<I[K]> | null : unknown;
  column(input: Name<I>, field: string, type: "number"): readonly (number | null)[] | null;
  column(input: Name<I>, field: string, type: "string"): readonly (string | null)[] | null;
  column(input: Name<I>, field: string, type: "boolean"): readonly (boolean | null)[] | null;
  column(input: Name<I>, field: string, type?: "number" | "string" | "boolean" | "any"): readonly unknown[] | null;
  listen(sound: Sound): Heard;
  listen(sound: Sound | null): Heard | null;
  realTime(): number;
  openSound(path: string): SoundFile | null;
  openFilm(path: string): Film | null;
  openLive(device: string): Live | null;
  report(value: Typed<T, "report">): void;
  watchFile(path: string): string;
  againIn(seconds: number): void;
  warn(words: string): void;
}
interface Past<C, I, O, T> { readonly inputs: Values<I>; readonly outputs: Results<O>; readonly config: C; readonly state: Typed<T, "state"> | null }
interface Remembering<C, I, O, T> {
  readonly previous: Past<C, I, O, T> | null;
  changed(input: keyof I): boolean;
  rises(input: Name<I>): boolean;
  saveState(value: Typed<T, "state"> | null): void;
}
export interface Ticking {
  readonly tick: number;
  readonly delta: number;
  readonly simulationHz: number;
  ticksFor(seconds: number): number;
  rest(): void;
  recordTrace(input: unknown, output: unknown): void;
}
export type Trace = number | boolean | null | readonly Trace[];
interface Playing { play(sound: Sound | null, device?: string | null): void }
interface Driving { drive(control: string, value: unknown): void }
interface Saving { readonly saver: Saver }
interface Recording { readonly recorded: unknown; record(make: () => unknown): void }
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

export interface Hand {
  readonly x: number;
  readonly y: number;
  readonly dx: number;
  readonly dy: number;
  readonly from: { readonly x: number; readonly y: number };
  readonly shift: boolean;
  readonly gesture: "press" | "drag" | "type" | "paste" | "go";
  readonly text: string;
  readonly value: number;
  readonly path: readonly (string | number)[];
  moved(from: number, way: number, share: number | ((way: number) => number), limits?: { readonly min?: number; readonly max?: number; readonly stops?: number | readonly number[] }): number;
  settled(value: number, share: number, stops?: number | readonly number[]): number;
  turned(degrees: number, near: number): number;
  taken(place: Vector2, reach: number): Vector2 | null;
}
type Started<C, V> = { readonly [K in keyof C | keyof V]-?: K extends keyof C ? C[K] | (K extends keyof V ? Exclude<V[K], undefined> : never) : K extends keyof V ? V[K] : never };
export interface Action<C = unknown, I = {}, D = unknown> extends Hand {
  readonly config: C;
  readonly inputs: Values<I>;
  readonly start: Started<C, Values<I>>;
  readonly names: Names<I>;
  readonly connected: readonly Name<I>[];
  readonly data: D;
}

export interface Port<T = unknown> {
  readonly name: string;
  readonly connected: boolean;
  readonly label: string;
  readonly shape: Kind<T>;
  readonly value: T | null;
  readonly all: readonly (T | null)[];
}
export type Ports<I> = { readonly [K in keyof I as Of<I, K>]-?: Each<Exclude<I[K], undefined>, Port<Exclude<Given<I[K]>, undefined>>, readonly Port<Exclude<Given<I[K]>, undefined>>[]> };
export interface Monitor extends Size { readonly id: string; readonly name: string; readonly place: Vector4; readonly gone?: boolean }
export interface Face<C = Table<unknown>, P = Table<Port | readonly Port[]>> {
  readonly config: C;
  readonly ports: P;
  readonly error: string | null;
  readonly busy: boolean;
  readonly item: number;
  readonly windows: { readonly monitors: readonly Monitor[]; readonly open: string | null };
  readonly trace: { readonly points: readonly (readonly [number, Trace, Trace])[]; readonly now: number; readonly span: number } | null;
  keep<T>(view: T, fits: (view: T) => boolean): T;
  open(name: string, build: () => Part): Press;
}
interface Display<C, I, O, T, L> extends Face<C, Ports<I>> {
  readonly outputs: Results<O>;
  readonly allOutputs: { readonly [K in keyof O]: readonly (Given<O[K]> | null)[] };
  readonly report: Typed<T, "report"> | null;
  readonly preview: L | null;
}

interface Sample<I> { readonly inputs: Values<I>; readonly time: number; readonly sequence: number }
export interface Connection<C = unknown, O = {}> {
  readonly id: string;
  readonly config: C;
  readonly signal: AbortSignal;
  emit(values: Made<O>): void;
  watch<V>(control: string, callback: (value: V, outputs: Results<O>) => void): () => void;
  complain(words: string | null): void;
  sent(): void;
}
type Fit = (picture: Picture, size: Size) => Picture;
type Only<T, K extends PropertyKey> = T & (T extends object ? { readonly [P in keyof T as string extends P ? never : P extends K ? never : P]: never } : null);
type Async<T> = T | Promise<T>;

export interface Definition<S, I, O, T, R, L, A, Remembers, Ticks, Plays, Drives, Saves, Ahead, W extends Wave> {
  readonly name?: string | ((settings: Chosen<S, W>) => string | undefined);
  readonly description?: string;
  readonly tags?: readonly string[];
  readonly icon?: string;
  readonly accent?: string;
  readonly types?: T;
  readonly remembers?: Remembers;
  readonly everyTick?: Ticks;
  readonly speaker?: Plays;
  readonly drives?: Drives;
  readonly saves?: Saves;
  readonly ahead?: Ahead;
  readonly settings?: S | ((values: Table<undefined>) => S);
  readonly channel?: W;
  readonly heavy?: number;
  readonly lasts?: string;
  readonly restart?: readonly string[];
  readonly instead?: Table<readonly string[]>;
  readonly window?: { readonly monitor: keyof S; readonly fit?: Fit };
  readonly camera?: { readonly name: string; readonly on: string; readonly fit?: Fit };
  readonly inputs?: I | ((values: Chosen<S, W> & Table<undefined>) => I);
  readonly outputs?: O | ((values: Config<S, I, W>) => O);
  readonly inFilm?: true | ((facts: { readonly config: Config<S, I, W> }) => boolean);
  downloads?(): readonly { readonly file: string; readonly size: number }[];
  execute?(context: Always<Config<S, I, W>, I, O, T>
    & If<Remembers, Remembering<Config<S, I, W>, I, O, T>> & If<Ticks, Ticking> & If<Plays, Playing> & If<Drives, Driving> & If<Saves, Saving> & (Ahead extends string ? Recording : unknown)): Async<Only<R, keyof O>>;
  connect?(context: Connection<Config<S, I, W>, O>): Async<void | ((sample: Sample<I>) => Async<void>)>;
  preview?(context: Facts<Config<S, I, W>, I> & { readonly inputs: Values<I>; readonly outputs: Results<O>; readonly report: Typed<T, "report"> | null }): L;
  readonly actions?: { readonly [K in keyof A]: (event: Action<Config<S, I, W>, I, T extends { readonly data: { readonly [P in K]: infer D } } ? D : unknown>) => Only<A[K], keyof Config<S, I, W>> };
  display?(context: Display<Config<S, I, W>, I, O, T, L>): readonly Part[];
}
