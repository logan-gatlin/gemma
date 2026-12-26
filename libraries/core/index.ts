import type { Instruments, Surfaces, Widgets } from "./face.ts";
import type {
  Color, Config, Definition, Fields, Input, Inputs, Kind, Literal, Made, Media, Mesh, Numbers, Output, Outputs, Picture, Placed, Points, Range, Rows, Setting, Settings, Shape, Sound, Table, Transform, Transforms,
  Types, ValueOf, Vector, Vector2, Vector3, Wave, Writing,
} from "./types.ts";
import { each, vectors } from "./internal.ts";

export type * from "./types.ts";
export type * from "./face.ts";

export function node<
  I extends Inputs, S extends Settings = {}, O extends Outputs = {}, T extends Types = {}, const R extends Made<O> = Made<O>, L = unknown, const A extends Table<Partial<Config<S, I, W>>> = {},
  Remembers extends boolean = false, Ticks extends boolean = false, Plays extends boolean = false, Drives extends boolean = false, Saves extends boolean = false, Ahead extends string | undefined = undefined, W extends Wave = never,
>(definition: Definition<S, I, O, T, R, L, A, Remembers, Ticks, Plays, Drives, Saves, Ahead, W>): object {
  return definition;
}

type Saying<T> = Pick<Setting<T>, "label" | "check">;
export function input<T, const V extends NoInfer<T> | null = null>(type: Kind<T>, value = null as V, words = "", options?: Saying<NoInfer<T>>): Input<T, V> {
  return { input: type, value, words, ...options };
}
export function output<T>(type: Kind<T> | undefined, words = "", options?: { readonly label?: string }): Output<T> {
  return { output: type, words, ...options };
}
export function setting<T, const V extends NoInfer<T> | null = null>(type: Kind<T>, value = null as V, words = "", options?: Saying<NoInfer<T>>): Setting<T, V> {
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
  return kindOf<Color>({ type: "color", union: [3, 4].map(length => kindOf<Color>({ ...vector(length, { min: 0, max: 1 }), name: "color" })) });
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
export function optional<T>(type: Kind<T>) {
  return { ...kindOf<T | undefined>({ type: "optional" }), optional: type };
}
export function literal<const T extends Literal>(value: T) {
  return kindOf<T>({ type: "literal", literal: value });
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

export const ui = toolkit<Widgets>("ui");
export const gp = toolkit<Surfaces>("gp");
export const instruments = toolkit<Instruments>("instruments");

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
export const read = media("read");
export const write = media("write");
export const keep = media("keep");
export const download = media("download");
