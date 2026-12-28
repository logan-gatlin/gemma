import { array, choice, input, number, output, sound, string, struct, texture, union, vector, type Kind, type Numbers, setting, typeOf } from "@gemma/core";
import { itemOf, keysOf, lengthOf, node } from "@gemma/core/internal.ts";
import { canvas, field, plate, travel } from "@gemma/ui";
import { example } from "./lists.ts";

const numeric = [number(), vector(2), vector(3), vector(4)];
const countable = [string(), texture(), sound(), struct({})];

const ways = {
  Sum: (a: number, b: number) => a + b,
  Mean: (a: number, b: number) => a + b,
  Min: Math.min,
  Max: Math.max,
  Count: null,
};
type Way = keyof typeof ways;
type Measure = number | Numbers;
type Step = (a: number, b: number) => number;
const measured = (value: unknown): value is Measure => typeof value === "number" || Array.isArray(value);
const measures = (shape: Kind): shape is Kind<Measure> => (shape.union ?? [shape]).every(({ type, items }) => type === "number" || items?.type === "number");
const finite = (value: Measure) => typeof value === "number" ? Number.isFinite(value) : value.every(Number.isFinite);
function each(a: Measure, b: Measure, of: Step): Measure {
  if (typeof a === "number" && typeof b === "number") return of(a, b);
  if (typeof a === "number" || typeof b === "number" || a.length !== b.length) throw "The items have different sizes";
  return a.map((n, i) => of(n, b[i]));
}

function add(list: readonly unknown[], way: Way, none?: () => Measure) {
  const soFar = new Array<Measure | null>(list.length), of: Step | null = ways[way];
  let held: Measure | null = null, count = 0, last: Measure | null = way === "Count" ? 0 : null;
  for (let i = 0; i < list.length; i++) {
    const value = list[i];
    if (value === null) {
      soFar[i] = null;
      continue;
    }
    count++;
    if (of) {
      if (!measured(value)) throw `${way} needs numbers`;
      held = held === null ? value : each(held, value, of);
    }
    soFar[i] = last = !of ? count : way === "Mean" && held !== null ? each(held, held, n => n / count) : held;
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
    const y = (n: number) => Math.round(100 * (base - (base - 14) * (most === least ? 0 : (n / 2 - least / 2) / (most / 2 - least / 2)))) / 100;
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
  description: "Make one number from a list of numbers",
  tags: ["sum", "mean", "average", "min", "minimum", "max", "add", "least", "smallest", "greatest", "largest", "count", "how many items", "length", "size",
    "running total", "cumulative", "reduce", "maximum", "center", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
    <path d="M13.8 5V3H4.2l5 6-5 6h9.6v-2"/>
  </svg>`,
  settings: { way: setting(choice(...keysOf(ways)), "Sum") },
  inputs: { list: input(array(union(...numeric, ...countable)), null, "The numbers to combine, or any items to count.") },
  outputs({ way }) {
    const list = typeOf("list"), item = list && way !== "Count" ? itemOf(list) : number(), value = measures(item) ? item : number();
    return {
      value: output(value, "The result for the whole list.", { label: way }),
      soFar: output(array(value, lengthOf(list)), "The result up to each item, as a list."),
    };
  },
  execute({ list, way }) {
    if (!list) return null;
    const { value, soFar } = add(list, way, () => {
      const { items, length } = itemOf(typeOf("list"));
      return items && typeof length === "number" ? Array<number>(length).fill(0) : 0;
    });
    if (value !== null && !finite(value)) throw "The result is too large";
    return { value, soFar };
  },
  display({ list, way }, last) {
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
    );
  },
});
