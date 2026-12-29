import { any, array, boolean, choice, input, node, number, output, string, union, type Table, setting, optional, typeOf, type Kind } from "@gemma/core";
import { diagram, fraction, indexed, indices, itemOf, lengthOf, mustMatch, series } from "@gemma/core/internal.ts";
import { canvas, field, plate, travel, type Pen } from "@gemma/ui";
import { chip, cord, cordColors, example } from "./lists.ts";
import { numericOrder } from "./order.ts";

const ways = ["Rising", "Falling"] as const, ranks: Table<number> = { boolean: 0, number: 1, string: 2 };
const texts = new Intl.Collator("en", { numeric: true });
type Way = typeof ways[number];
type Key = number | string | boolean | null;
const sortable = (value: unknown): value is Key => value === null || Object.hasOwn(ranks, typeof value);

function compare(a: Key, b: Key) {
  if (typeof a === "string" && typeof b === "string") return texts.compare(a, b);
  return typeof a === typeof b ? Number(a) - Number(b) : ranks[typeof a] - ranks[typeof b];
}

function orderOf(keys: readonly Key[], way: Way) {
  const sign = way === "Falling" ? -1 : 1, full: number[] = [], empty: number[] = [];
  keys.forEach((key, i) => (key === null ? empty : full).push(i));
  return full.sort((a, b) => sign * compare(keys[a], keys[b])).concat(empty);
}

const width = 212, edge = 8, few = 6;

interface Scale { readonly levels: ArrayLike<Key>; readonly ends: readonly number[] }
function scaleOf(keys: readonly Key[], order: readonly number[], way: Way): Scale {
  const first = keys[order[0]], last = keys[order.findLast(at => keys[at] !== null) ?? order[0]];
  if (typeof first !== "string" && typeof first === typeof last) return { levels: keys, ends: [Number(first), Number(last)] };
  const levels: Key[] = keys.map(() => null);
  order.forEach((at, i) => { if (keys[at] !== null) levels[at] = way === "Falling" ? order.length - i : i + 1; });
  return { levels, ends: [0, order.length] };
}

interface Diagram {
  readonly count: number; readonly before: readonly Key[]; readonly after: readonly Key[]; readonly ends: readonly number[];
  readonly cords: readonly number[]; readonly label: string;
}

function overview({ levels, ends }: Scale, order: ArrayLike<number>): Diagram {
  const count = order.length, columns = Math.min(98, count), drawn = Math.min(count, 48);
  const sample = (sorted: boolean) => Array.from({ length: columns }, (_, i) => {
    const at = Math.floor(i * count / columns), key = levels[sorted ? order[at] : at];
    return key !== key ? null : key;
  });
  const cords = Array.from({ length: drawn }, (_, k) => order[Math.floor((k + 0.5) * count / drawn)]);
  const label = Array.from({ length: Math.min(12, count) }, (_, i) => order[i]).join("  ") + (count > 12 ? "  …" : "");
  return { count, before: sample(false), after: sample(true), ends, cords, label };
}

function bars(p: Pen, levels: readonly Key[], ends: readonly number[], base: number, color: string) {
  const room = 42, count = levels.length, step = (width - 2 * edge) / count;
  const low = Math.min(0, ...ends), high = Math.max(0, ...ends), wide = step - Math.min(1, 0.25 * step);
  const y = (n: number) => base - room * fraction(n, low, high), zero = y(0);
  for (let i = 0; i < count; i++) {
    const level = levels[i];
    if (level === null) continue;
    const top = y(Number(level));
    p.rect(edge + i * step, Math.min(zero, top), wide, Math.max(1, Math.abs(top - zero)), color);
  }
  if (low < 0) p.path([[edge, zero], [width - edge, zero]], { stroke: "faint" });
}

const rows = { list: 23, by: 70, sorted: 129, order: 176 }, height = 195;

export default node({
  name: "Sort", accent: "#8fc7ff",
  description: "Put a list in order, by its own numbers or texts or by a second list",
  tags: ["order", "arrange", "rank", "ascending", "descending", "alphabetical", "smallest", "largest", "array", "list"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
    <path d="M3 14.8v-3.2M7 14.8V9M11 14.8V6.2M15 14.8V3"/>
  </svg>`,
  settings: { way: setting(choice(...ways), "Rising") },
  inputs: {
    list: input(array(any()), null, "The list to put in order."),
    by: input(optional(array(union(number(), string(), boolean()))), null, "A number, text or switch for each item to sort by, instead of the items themselves."),
  },
  outputs: () => ({
    sorted: output(array(itemOf(typeOf("list")), lengthOf(typeOf("list"))), "The list in its new order."),
    order: output(array(number(), lengthOf(typeOf("list"))), "The old index of each item, in the new order."),
  }),
  execute(given) {
    const source = indexed("list"), way = given.way;
    if (source) {
      const levels = series("by") ?? (given.by === undefined ? series("list") : undefined);
      if (levels !== undefined && typeof levels !== "number") {
        mustMatch(["List", "By"], source, levels);
        const rows = numericOrder(levels, way === "Falling");
        const last = rows.findLast(at => !Number.isNaN(levels[at])) ?? rows[0];
        diagram(overview({ levels, ends: [levels[rows[0]], levels[last]] }, rows));
        return { sorted: source.take(rows), order: indices(rows) };
      }
    }
    const { list, by } = given;
    const keys = by === undefined ? list : by;
    if (!list || !keys) return null;
    if (!keys.every(sortable)) throw "Connect a list of numbers, texts or switches to By, one for each item.";
    mustMatch(["List", "By"], list, keys);
    const order = orderOf(keys, way);
    return { sorted: order.map(i => list[i]), order };
  },
  display({ list, by, way }, last) {
    const view = diagram<Diagram>(), order = last.order;
    const type = typeOf<Kind>("list"), preview = !type && by === undefined, values = preview ? example : list, sorted = preview ? orderOf(example, way) : order as readonly number[] | null;
    const count = view?.count ?? values?.length ?? 0, pitch = Math.min(66, (width - 2 * edge) / Math.max(1, count)), opacity = preview ? 0.48 : 1;
    const place = (i: number) => width / 2 + (i + 0.5 - count / 2) * pitch;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!count) return p.show(null, 0, 0, width, height);
      if (count <= few && values) {
        const kind = itemOf(type);
        values.forEach((value, i) => {
          chip(p, value, place(i), rows.list, pitch - 4, 27, kind, opacity);
          if (by) p.show(by[i], place(i) - pitch / 2 + 2, rows.by - 10, pitch - 4, 20, { size: 12 });
        });
        if (!sorted) return p.show(null, 0, rows.sorted - 14, width, 28);
        sorted.forEach((at, i) => {
          const x = travel("end:" + at, place(i)), color = cordColors[at];
          p.path(cord(place(at), x, by ? 81 : 40, 112), { stroke: color, width: 3.4, lift: 1, opacity });
          chip(p, values[at], x, rows.sorted, pitch - 4, 27, kind, opacity);
          p.show(at, x - 12, rows.order - 10, 24, 20, { color, size: 13, opacity });
        });
        return;
      }
      const keys = by ?? values;
      const chart = view ?? (sorted && keys?.every(sortable) && overview(scaleOf(keys, sorted, way), sorted));
      if (!chart) return p.show(null, 0, 0, width, height);
      bars(p, chart.before, chart.ends, 50, "quiet");
      bars(p, chart.after, chart.ends, 146, "cable");
      chart.cords.forEach((at, k) => {
        const i = Math.floor((k + 0.5) * count / chart.cords.length);
        p.path(cord(place(at), place(i), 52, 100), { stroke: "cable", opacity: 0.35 });
      });
      p.show(chart.label, edge, rows.order - 10, width - 2 * edge, 20, { size: 12, align: "start", color: "quiet" });
    }).ports({ input: "list", at: rows.list / height }).ports({ input: "by", at: rows.by / height })
      .ports({ output: "sorted", at: rows.sorted / height }).ports({ output: "order", at: rows.order / height });
    return plate(panel, field("way", { label: "" }));
  },
});
