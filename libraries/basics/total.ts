import { type Color, type Kind, type Numbers, type Picture, type Sound, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { fraction, itemOf, kindsOf, plugged, roundoff, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, plate, travel } from "@gemma/ui";
import { example } from "./lists.ts";

type Axis = "List" | "Vector";
type Way = "Sum" | "Mean" | "Min" | "Max" | "Count";
type Coordinates = Vector2 | Vector3 | Vector4 | Color;
type Measure = number | Coordinates;
type Countable = Measure | string | Picture | Sound | Record<string, unknown>;
type List = readonly (Countable | null)[] | Coordinates;
type Items<T, V> = T extends Coordinates | readonly Countable[] ? readonly V[] : readonly (V | null)[];
type Amount = Measure | readonly (number | null)[];
type Combined<T> = T extends readonly (Vector2 | null)[] ? Vector2
  : T extends readonly (Vector3 | null)[] ? Vector3
  : T extends readonly (Vector4 | Color | null)[] ? Vector4 : Coordinates;
type Reduced<T, A, W> = T extends Coordinates ? A extends "Vector" ? number : W extends "Count" ? number : T
  : T extends readonly (Coordinates | null)[] ? A extends "Vector" ? Items<T, number> : W extends "Count" ? number : Combined<T>
  : number;

type Row<T> = {
  /** The numbers to combine, or any items to count. */
  list: T;
};

type Result<V, T = List> = {
  /** The result for the whole list. */
  value: V | undefined;
  /** The result up to each item, as a list. */
  soFar: Items<T, V>;
};

const measured = (value: unknown): value is Measure => typeof value === "number" || Array.isArray(value) && value.length >= 2 && value.length <= 4 && value.every(n => typeof n === "number");
const sizeOf = (value: Measure) => typeof value === "number" ? 1 : value.length;

function vectorOf(width: number, part: (i: number) => number): Coordinates {
  if (width === 2) return [part(0), part(1)];
  if (width === 3) return [part(0), part(1), part(2)];
  return [part(0), part(1), part(2), part(3)];
}

function add(list: Numbers, way: Way): { value: number | undefined; soFar: (number | null)[] };
function add(list: readonly unknown[], way: Way, none?: () => Measure): { value: Measure | undefined; soFar: (Measure | null)[] };
function add(list: readonly unknown[], way: Way, none?: () => Measure) {
  const soFar = new Array<Measure | null>(list.length), parts: { sum: number; rest: number; tail: number; scale: number }[] = [];
  let count = 0, last: Measure | undefined = way === "Count" ? 0 : undefined;
  function take(n: number, index: number) {
    const part = parts[index] ??= { sum: 0, rest: 0, tail: 0, scale: 1 };
    if (way === "Min") return part.sum = count === 1 ? n : Math.min(part.sum, n);
    if (way === "Max") return part.sum = count === 1 ? n : Math.max(part.sum, n);
    if (way === "Mean" && !Number.isFinite(part.sum + n / part.scale)) {
      part.sum /= 2;
      part.rest /= 2;
      part.tail /= 2;
      part.scale *= 2;
    }
    const more = n / part.scale, next = part.sum + more;
    const lost = roundoff(part.sum, more, next);
    if (lost) {
      const rest = part.rest + lost;
      part.tail += roundoff(part.rest, lost, rest);
      part.rest = rest;
    }
    part.sum = next;
    const value = (next + part.rest + part.tail) / (way === "Mean" ? count / part.scale : 1);
    if (!Number.isFinite(value)) throw "The total is too large. Use smaller numbers.";
    return value;
  }
  for (let i = 0; i < list.length; i++) {
    const value = list[i];
    if (value === null) {
      soFar[i] = null;
      continue;
    }
    count++;
    if (way === "Count") last = count;
    else {
      if (!measured(value)) throw `${way} needs numbers`;
      if (last !== undefined && sizeOf(last) !== sizeOf(value)) throw "The items have different sizes";
      last = typeof value === "number" ? take(value, 0) : vectorOf(value.length, i => take(value[i], i));
    }
    soFar[i] = last;
  }
  return { value: last === undefined && way === "Sum" ? none?.() ?? 0 : last, soFar };
}

const coordinates = (kind?: Kind) => !!kind && kindsOf(kind).every(({ type }) => type === "vector" || type === "color");
const single = (list: List | undefined, kind?: Kind): list is Coordinates => typeof list?.[0] === "number" && coordinates(kind);

function vectors(list: List, item: Kind) {
  for (let i = 0; i < list.length; i++) if (list[i] != null) return Array.isArray(list[i]);
  return coordinates(item);
}

function reduce<T extends List, A extends Axis, W extends Way>(list: T, way: W, axis: A, kind?: Kind): Result<Reduced<T, A, W>, T>;
function reduce(list: List, way: Way, axis: Axis, kind?: Kind): Result<Amount> {
  if (single(list, kind)) return add(axis === "List" ? [list] : list, way);
  const item = itemOf(kind);
  if (axis === "Vector" && vectors(list, item)) {
    const totals = list.map(point => {
      if (point === null) return null;
      if (!measured(point) || typeof point === "number") throw "Vector needs vectors";
      return add(point, way);
    });
    return { value: totals.map(row => row?.value ?? null), soFar: totals.map(row => row?.soFar ?? null) };
  }
  return add(list, way, () => item.items && item.length ? vectorOf(item.length, () => 0) : 0);
}

const width = 236, height = 104, edge = 9, base = height - 12, tones = ["#ff8f7d", "#7de39a", "#7db8ff", "#d9b3ff"];

function graph(list: readonly unknown[] | undefined, soFar: Result<Amount>["soFar"] | undefined, way: Way, preview: boolean) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!list?.length || !soFar) return p.show(null, 0, 0, width, height);
    const count = list.length, columns = Math.min(109, count), step = (width - 2 * edge) / columns, gap = Math.min(1.5, 0.25 * step);
    const first = soFar.find(value => value !== null), parts = typeof first === "number" ? 0 : first?.length ?? 0;
    const of = (value: unknown, part: number) => !measured(value) ? null : typeof value === "number" ? value : value[part];
    const stacked = way === "Sum" || way === "Count", dense = stacked && count > 48, tracks = Array.from({ length: parts || 1 }, (_, i) => i);
    let least = 0, most = 0;
    for (const value of stacked ? soFar : list) for (const part of tracks) {
      const n = of(value, part);
      if (n === null) continue;
      least = Math.min(least, n);
      most = Math.max(most, n);
    }
    const y = (n: number) => Math.round(100 * (base - (base - 14) * fraction(n, least, most))) / 100;
    const wide = step - gap;
    if (least < 0) p.path([[edge, y(0)], [width - edge, y(0)]], { stroke: "faint" });
    for (const part of tracks) {
      let trace = "", pen = "M", before = 0;
      for (let k = 0; k < columns; k++) {
        const i = Math.floor((k + 1) * count / columns) - 1, value = of(list[i], part), now = of(soFar[i], part), x = Math.round(100 * (edge + k * step)) / 100;
        if (now === null) {
          pen = "M";
          continue;
        }
        const [a, b] = dense ? [y(0), y(now)] : stacked ? [y(before), y(now)] : [y(0), y(value ?? 0)], top = Math.min(a, b);
        if (!parts) p.rect(x, top, wide, Math.max(1, Math.abs(a - b)), dense ? "#5fae9c60" : stacked ? "#5fae9c" : "#58777b");
        trace += `${pen === "M" ? `M${x} ${y(now)}` : `H${x}V${y(now)}`}h${wide}`;
        [pen, before] = ["", now];
      }
      if (trace) p.path(trace, { stroke: parts ? tones[part] : "#e8f4ee", width: parts ? 2 : 1.6 });
      const end = of(soFar.findLast(value => value !== null) ?? null, part);
      if (end === null) continue;
      const level = travel(`level:${part}`, y(end));
      p.path([[edge, level], [width - 3, level]], { stroke: parts ? tones[part] : "cable", opacity: 0.55, width: 1.2 });
    }
    if (preview) p.rect(4, 4, width - 8, height - 8, { fill: "#13232594", radius: 4 });
  });
}

export default class Total<T extends List, A extends Axis = "List", W extends Way = "Sum"> {
  static meta = {
    name: "Total",
    accent: "#8fc7ff",
    description: "Combine a list of numbers or the coordinates of each vector",
    tags: ["sum", "mean", "average", "min", "minimum", "max", "add", "least", "smallest", "greatest", "largest", "count", "how many items", "length", "size",
      "running total", "cumulative", "reduce", "maximum", "coordinates", "components", "center", "array", "list"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
      <path d="M13.8 5V3H4.2l5 6-5 6h9.6v-2"/>
    </svg>`,
  };
  axis = "List" as A;
  way = "Sum" as W;

  execute({ list }: Row<T>): Result<Reduced<T, A, W>, T> {
    return reduce(list, this.way, this.axis, typeOf<Kind>("list"));
  }

  display({ list }: Partial<Row<T>>, output?: Result<Reduced<T, A, W>, T>) {
    const { axis, way } = this;
    const preview = !plugged("list"), kind = typeOf<Kind>("list"), alone = single(list, kind);
    const shown = preview ? add(example, way) : output;
    let source: readonly unknown[] | undefined = preview ? example : alone && axis === "List" ? [list] : list;
    let { value, soFar }: Partial<Result<Amount>> = shown ?? {};
    const points = list && (alone || vectors(list, itemOf(kind)));
    if (points && !alone && axis === "Vector") {
      source = Array.isArray(list[0]) ? list[0] : undefined;
      value = Array.isArray(value) ? value[0] ?? undefined : undefined;
      soFar = Array.isArray(soFar?.[0]) ? soFar[0] : undefined;
    }
    const result = canvas(width, 44, p => {
      p.rect(0, 0, width, 44, "glass");
      if (typeof value === "number" || value == null) p.show(value, 12, 0, width - 24, 44, { size: 24, align: "end", color: preview ? "faint" : "cable" });
      else value.forEach((n, i) => {
        const w = (width - 14) / value.length;
        p.show(n, 10 + i * w, 0, w - 6, 44, { size: 15, color: tones[i], align: "end" });
      });
    });
    return plate(
      graph(source, soFar, way, preview).ports({ input: "list", output: "soFar" }),
      result.ports({ output: "value", label: way }), field("way", { label: "" }),
      (axis === "Vector" || points) && field("axis", { label: "" }),
    );
  }
}
