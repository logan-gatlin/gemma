declare const holds: unique symbol;
declare const free: unique symbol;
declare const alpha: unique symbol;

export type Table<T> = Readonly<Record<string, T>>;
export type Literal = string | number | boolean | null;
type Flat<T> = { [K in keyof T]: T[K] };

export type Word = "any" | "number" | "boolean" | "string" | "address" | "sound" | "texture" | "mesh" | "array" | "vector" | "color" | "points" | "struct" | "transform" | "path" | "drawing" | "optional" | "union" | "choice" | "literal";
interface Limits { readonly min?: number; readonly max?: number; readonly step?: number; readonly unit?: string }
export interface Writing { readonly rows?: number; readonly language?: "javascript" | "json" | "wgsl"; readonly hint?: string; readonly help?: readonly (readonly [string, string])[] }
type Digit = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9;
export interface Shape extends Limits, Writing {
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
export type Kind<T = unknown, Optional extends boolean = boolean> = Shape & { readonly [holds]: T } & (
  boolean extends Optional ? {} : Optional extends true
    ? { readonly [free]?: true; readonly optional: Kind<Exclude<T, undefined>> }
    : { readonly [free]?: false }
);
export type ValueOf<K> = K extends { readonly [holds]: infer T } ? T : never;
type Missing<K> = K extends { readonly optional: Kind } ? true : unknown extends ValueOf<K> ? false : undefined extends ValueOf<K> ? true : false;
export type Fields<F> = Flat<
  & { readonly [K in keyof F as Missing<F[K]> extends true ? never : K]: ValueOf<F[K]> }
  & { readonly [K in keyof F as Missing<F[K]> extends true ? K : never]?: Exclude<ValueOf<F[K]>, undefined> }
>;

export type Numbers = readonly number[];
export type Same<V> = { readonly [K in keyof V]: number };
export type Vector2 = readonly [number, number];
export type Vector3 = readonly [number, number, number];
export type Vector4 = readonly [number, number, number, number];
export type Color = readonly [number, number, number, number & { readonly [alpha]?: true }];
type Row<N extends number, T extends readonly number[] = []> = T["length"] extends N ? T : Row<N, readonly [...T, number]>;
export type Vector<N extends number> = number extends N ? readonly number[] : N extends N ? Row<N> : never;

export type Transform<N extends 2 | 3 = 2 | 3> = N extends 2
  ? import("./internal.ts").Planar
  : import("./internal.ts").Spatial;

interface Laid { readonly position?: Vector2; readonly rotation?: number; readonly scale?: number | Vector2; readonly pivot?: Vector2 }
export interface Placed { readonly position?: Vector2 | Vector3; readonly rotation?: number | Vector3; readonly scale?: number | Vector2 | Vector3; readonly pivot?: Vector2 | Vector3 }
export interface Transforms {
  from(place?: Laid): Transform<2>;
  from(place: Placed & ({ readonly position: Vector3 } | { readonly rotation: Vector3 } | { readonly scale: Vector3 } | { readonly pivot: Vector3 })): Transform<3>;
  from(place: Placed): Transform;
  join(parent: Transform<2>, child: Transform<2>): Transform<2>;
  join(parent: Transform<3>, child: Transform): Transform<3>;
  join(parent: Transform, child: Transform<3>): Transform<3>;
  join(parent: Transform, child: Transform): Transform;
  inverse<N extends 2 | 3>(t: Transform<N>): Transform<N> | null;
}

export type PixelData = Uint8Array | Float16Array | Float32Array;
export interface Samples { rgba8: Uint8Array; rgba16f: Float16Array; r8: Uint8Array; r32f: Float32Array; rg32f: Float32Array }
export type Format = keyof Samples;
export interface Size { readonly width: number; readonly height: number }
export interface PictureSource extends Size { readonly data: Filling<PixelData> }
export interface Picture extends PictureSource { readonly data: PixelData }
export type Bounds = readonly [Vector2, Vector2, Vector2];
interface Patch {
  readonly id: number; readonly name: string; readonly size: Vector2; readonly corners: readonly Vector2[];
  readonly neighbors: readonly ({ readonly face: number; readonly edge: number } | null)[];
}
declare const attributes: unique symbol;
interface Corners<T, C> { readonly [attributes]?: C; readonly position: T; readonly normal?: T; readonly uv?: T; readonly color?: T; readonly face?: T }
interface Trim { readonly faces?: readonly Patch[]; readonly box?: Bounds; readonly closed?: boolean }
export type Mesh<C extends Table<Kind> = {}> = Corners<Float32Array, C> & Trim & { readonly [K in keyof C as string extends K ? never : K]: Float32Array };
declare const item: unique symbol;
interface Listing<T> { readonly [item]?: T; readonly [Symbol.iterator]?: never; readonly length: number }
export type Points<T = unknown> = Listing<T> & { readonly [K in keyof T as string extends K ? never : K]: Column<T[K]> };
export interface Sound { readonly samples: Float32Array; readonly rate: number }

type Column<T> = [Exclude<T, undefined>] extends [string] ? string[] : [Exclude<T, undefined>] extends [boolean] ? boolean[] : Float64Array;
type Results<R> = R extends AsyncGenerator<infer Y> ? Y : Awaited<R>;
type RowsOf<N> = N extends { execute(...args: infer A): infer R }
  ? { readonly inputs: A extends [infer I] ? Readonly<I> : readonly {}[]; readonly outputs: Readonly<Results<R>> }
  : { readonly inputs: readonly Table<unknown>[]; readonly outputs: readonly Table<unknown>[] };
export interface Media {
  all<N = unknown>(): RowsOf<N> & { readonly index: number };
  warn(message: string): void;
  signal(): AbortSignal;
  delta(): number;
  glance(picture: PictureSource): Glance | null;
  read(address: "page:Area"): { readonly width: number; readonly height: number; readonly x: number; readonly y: number; readonly windowWidth: number; readonly windowHeight: number } | null;
  read(address: "page:Preferences"): { readonly dark: boolean; readonly calm: boolean } | null;
  read(address: "page:Scroll"): { readonly at: number; readonly end: number; readonly windowHeight: number; readonly sectionTop: number; readonly sectionHeight: number; readonly top: number; readonly height: number; readonly stick: number; readonly stickHeight: number } | null;
  read<T = unknown>(address: `page:${string}`): T | null;
  read(address: "channel:"): readonly string[];
  read<T = unknown>(address: `channel:${string}`): T | null;
  read(address: "mouse:"): { readonly x: number; readonly y: number; readonly buttons: readonly ("Left" | "Middle" | "Right" | "Back" | "Forward")[]; readonly wheel: number; readonly width: number; readonly height: number } | null;
  read(address: "key:"): readonly string[] | null;
  read(address: "screen:"): readonly { readonly name: string; readonly x: number; readonly y: number; readonly width: number; readonly height: number }[] | null;
  read(address: `sound:${string}`): Sound | null;
  read(address: `pad:${string}`): { readonly axes: readonly number[]; readonly buttons: readonly { readonly pressed: boolean; readonly touched: boolean; readonly value: number }[] } | null;
  read(address: `${"camera" | "screen" | "window"}:${string}`): Picture | null;
  read(address: `${"midi" | "udp"}:${string}`): readonly Uint8Array[] | null;
  read(address: `${"ws" | "wss"}://${string}`): readonly (string | Uint8Array)[] | null;
  read(address: `server:${string}`): { readonly link: string; readonly visitors: readonly { readonly id: number; readonly value: unknown; readonly sent: readonly unknown[] }[] } | null;
  read(address: `${"http" | "https"}://${string}` | `serial:${string}`): Buffer | null;
  read(address: `${string}/`): readonly string[] | null;
  read<T = Buffer>(address: string): T | null;
  write(address: string, value: unknown): boolean;
  keep<T>(name: string, value: T): T;
  keep<T = unknown>(name: string): T | null;
  download(address: string): Promise<string>;
}
export interface Glance extends Size { readonly data: Uint8Array | Float32Array }

export interface Door<Sent, Taken> {
  onmessage: ((event: { readonly data: Taken }) => void) | null;
  postMessage(message: Sent, given?: readonly object[]): void;
  addEventListener(event: "close", heard: () => void): void;
}

export type Gappy<T> = T extends readonly (infer Item)[] ? number extends T["length"] ? readonly (Gappy<Item> | null)[] : T : T extends Table<unknown> ? { [K in keyof T]: Gappy<T[K]> } : T;
export type Filled<T, K extends keyof T = keyof T> = T & { readonly [N in K]: Exclude<T[N], null> };
type Filling<T> = T | (() => T);

export interface Monitor extends Size { readonly id: string; readonly name: string; readonly place: Vector4; readonly gone?: boolean }
