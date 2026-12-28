import type { Surfaces } from "./face.ts";
import type {
  Answer, Color, Definition, Fields, Gappy, Input, Inputs, Kind, Literal, Media, Mesh, Output, Outputs, Picture, Points, Range, Setting, Settings, Shape, Sound, Table, Transform,
  ValueOf, Vector, Writing,
} from "./types.ts";
import { light, literal, transforms } from "./internal.ts";

export type * from "./types.ts";
export type * from "./face.ts";

export function node<
  I extends Inputs, S extends Settings = {}, O extends Outputs = {}, const R extends Answer<S, I, O> | null | void = Answer<S, I, O> | null | void,
>(definition: Definition<S, I, O, R>): object {
  return definition;
}

type Saying<T> = Pick<Setting<T>, "label" | "check">;
export function input<T, const V extends Gappy<NoInfer<T>> | null = null>(type: Kind<T>, value = null as V, words = "", options?: Saying<NoInfer<T>>): Input<T, V> {
  return { input: type, value, words, ...options };
}
export function output<T>(type: Kind<T> | undefined, words = "", options?: { readonly label?: string }): Output<T> {
  return { output: type, words, ...options };
}
export function setting<T, const V extends Gappy<NoInfer<T>> | null = null>(type: Kind<T>, value = null as V, words = "", options?: Saying<NoInfer<T>>): Setting<T, V> {
  return { setting: type, value, words, ...options };
}

const kindOf = <T>(shape: Shape) => shape as Kind<T>;

export function any() {
  return kindOf<unknown>({ type: "any" });
}
export function number(options: Range & Pick<Shape, "span"> = {}) {
  return kindOf<number>({ type: "number", ...options });
}
export function boolean(options: Pick<Shape, "names"> = {}) {
  return kindOf<boolean>({ type: "boolean", ...options });
}
export function string(options: Writing = {}) {
  return kindOf<string>({ type: "string", ...options });
}
export function address(what: string, options: Pick<Shape, "save"> = {}) {
  return kindOf<string>({ type: "address", address: what, ...options });
}
export function texture() {
  return kindOf<Picture>({ type: "texture" });
}
export function sound() {
  return kindOf<Sound>({ type: "sound" });
}
export function mesh(columns: Table<Kind>) {
  return kindOf<Mesh>({ type: "mesh", mesh: columns });
}
export function array<T>(items: Kind<T>, length?: number) {
  return kindOf<readonly T[]>({ type: "array", items, ...length !== undefined && { length } });
}
export function vector<N extends number>(length: N, options: Range & Pick<Shape, "names"> = {}) {
  return kindOf<Vector<N>>({ type: "vector", items: number(), length, ...options });
}
export function color() {
  return kindOf<Color>({ ...vector(4, { min: 0, max: 1 }), type: "color", name: "color" });
}
export function rgba(r: number, g: number, b: number, a = 1): Color {
  if (![r, g, b, a].every(Number.isFinite)) throw TypeError("rgba() takes red, green, blue and an optional alpha, each a number");
  return [r, g, b, a];
}
export function struct<F extends Table<Kind>>(fields: F, name?: string) {
  return kindOf<Fields<F>>({ type: "struct", fields, ...name !== undefined && { name } });
}
export function points<F extends Table<Kind>>(columns: F, name?: string, length?: number) {
  return kindOf<Points<Fields<F>>>({ ...array(struct(columns, name), length), type: "points" });
}
export function transform<N extends 2 | 3>(dimensions: N) {
  if (dimensions !== 2 && dimensions !== 3) throw RangeError("A transform has 2 or 3 dimensions");
  const names = ["x", "y", "z"].slice(0, dimensions);
  return kindOf<Transform<N>>({ ...struct(Object.fromEntries([...names, "origin"].map(name => [name, vector(dimensions)])), dimensions + "D transform"), type: "transform" });
}
export function optional<T>(type: Kind<T>): Kind<T | undefined> & { readonly optional: Kind<T> } {
  return { ...kindOf<T | undefined>({ type: "optional" }), optional: type };
}
export function union<K extends readonly Kind[]>(...types: K) {
  return kindOf<ValueOf<K[number]>>({ type: "union", union: types });
}
export function choice<const T extends Literal>(...values: T[]) {
  return kindOf<T>({ type: "choice", union: values.map(value => literal(value)) });
}

export function typeOf(input: string): Kind | undefined;
export function typeOf<T>(input: string): T | undefined;
export function typeOf(input: string) {
  return media("typeOf")(input);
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

export const gp = toolkit<Surfaces>("gp");

export { transforms };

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

const media = <K extends keyof Media>(name: K) => ((...given: unknown[]) => Reflect.get(globalThis, Symbol.for("gemma.media"))[name](...given)) as Media[K];

export const { linear: toLight, display: toScreen, brightness: brightnessOf } = light;

export const all = media("all");
export const read = media("read");
export const write = media("write");
export const keep = media("keep");
export const download = media("download");
export const signal = media("signal");
export const delta = media("delta");
export const glance = media("glance");
