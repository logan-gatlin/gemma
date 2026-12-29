import { array, choice, input, number, output, sound, string, struct, texture, union, vector, type Kind, type Numbers, setting, typeOf } from "@gemma/core";
import { fraction, itemOf, lengthOf, node, roundoff } from "@gemma/core/internal.ts";
import { canvas, field, plate, travel } from "@gemma/ui";
import { example } from "./lists.ts";

const numeric = [number(), vector(2), vector(3), vector(4)];
const countable = [string(), texture(), sound(), struct({})];

const listOfItems = array(union(...numeric, ...countable)), coordinates = array(number());
const ways = ["Sum", "Mean", "Min", "Max", "Count"] as const;
type Way = typeof ways[number];
type Measure = number | Numbers;
const measured = (value: unknown): value is Measure => typeof value === "number" || Array.isArray(value);
const sizeOf = (value: Measure) => typeof value === "number" ? 1 : value.length;
const measures = (shape: Kind): shape is Kind<Measure> => (shape.union ?? [shape]).every(({ type, items }) => type === "number" || items?.type === "number");

function add(list: readonly unknown[], way: Way, none?: () => Measure) {
  const soFar = new Array<Measure | null>(list.length), parts: { sum: number; rest: number; tail: number; scale: number }[] = [];
  let count = 0, last: Measure | null = way === "Count" ? 0 : null;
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
      if (last !== null && sizeOf(last) !== sizeOf(value)) throw "The items have different sizes";
      last = typeof value === "number" ? take(value, 0) : value.map(take);
    }
    soFar[i] = last;
  }
  return { value: last === null && way === "Sum" ? none?.() ?? 0 : last, soFar };
}

const width = 236, height = 104, edge = 9, base = height - 12, tones = ["#ff8f7d", "#7de39a", "#7db8ff", "#d9b3ff"];

type SoFar = readonly (number | readonly (number | null)[] | null)[];
function graph(list: readonly unknown[] | null, soFar: SoFar | null, way: Way, preview: boolean) {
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

export default node({
  whole: "each",
  name: "Total", accent: "#8fc7ff",
  description: "Combine a list of numbers or the coordinates of each vector",
  tags: ["sum", "mean", "average", "min", "minimum", "max", "add", "least", "smallest", "greatest", "largest", "count", "how many items", "length", "size",
    "running total", "cumulative", "reduce", "maximum", "coordinates", "components", "center", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M13.8 5V3H4.2l5 6-5 6h9.6v-2"/>
  </svg>`,
  settings: {
    way: setting(choice(...ways), "Sum"),
    axis: setting(choice("List", "Vector"), "List", "Combine all items in the list, or the coordinates of each vector separately."),
  },
  inputs: ({ axis }) => ({
    list: input(axis === "Vector" ? coordinates : listOfItems, null, "The numbers to combine, or any items to count."),
  }),
  outputs({ way }) {
    const list = typeOf<Kind>("list"), item = list && way !== "Count" ? itemOf(list) : number(), value = measures(item) ? item : number();
    return {
      value: output(value, "The result for the whole list.", { label: way }),
      soFar: output(array(value, lengthOf(list)), "The result up to each item, as a list."),
    };
  },
  execute({ list, way }) {
    if (!list) return null;
    return add(list, way, () => {
      const { items, length } = itemOf(typeOf("list"));
      return items && typeof length === "number" ? Array<number>(length).fill(0) : 0;
    });
  },
  display({ list, way, axis }, last) {
    const preview = !typeOf("list"), { value, soFar } = preview ? add(example, way) : last;
    const result = canvas(width, 44, p => {
      p.rect(0, 0, width, 44, "glass");
      if (typeof value === "number" || value == null) p.show(value, 12, 0, width - 24, 44, { size: 24, align: "end", color: preview ? "faint" : "cable" });
      else value.forEach((n, i) => {
        const w = (width - 14) / value.length;
        p.show(n, 10 + i * w, 0, w - 6, 44, { size: 15, color: tones[i], align: "end" });
      });
    });
    return plate(
      graph(preview ? example : list, soFar ?? null, way, preview).ports({ input: "list", output: "soFar" }),
      result.ports({ output: "value" }), field("way", { label: "" }),
      (axis === "Vector" || itemOf(typeOf("list")).items !== undefined) && field("axis", { label: "" }),
    );
  },
});
