import { any, array, boolean, choice, input, node, number, output, string, union, type Table, setting, optional, typeOf } from "@gemma/core";
import { itemOf, lengthOf, mustMatch } from "@gemma/core/internal.ts";
import { canvas, field, plate, travel, type Pen } from "@gemma/ui";
import { chip, cord, cordColors, example } from "./lists.ts";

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

interface Scale { readonly levels: readonly Key[]; readonly ends: readonly number[] }
function scaleOf(keys: readonly Key[], order: readonly number[], way: Way): Scale {
  const first = keys[order[0]], last = keys[order.findLast(at => keys[at] !== null) ?? order[0]];
  if (typeof first !== "string" && typeof first === typeof last) return { levels: keys, ends: [Number(first), Number(last)] };
  const levels: Key[] = keys.map(() => null);
  order.forEach((at, i) => { if (keys[at] !== null) levels[at] = way === "Falling" ? order.length - i : i + 1; });
  return { levels, ends: [0, order.length] };
}

function bars(p: Pen, { levels, ends }: Scale, order: readonly number[] | null, base: number, color: string) {
  const room = 42, count = Math.min(98, levels.length), step = (width - 2 * edge) / count;
  const low = Math.min(0, ...ends), high = Math.max(0, ...ends), wide = step - Math.min(1, 0.25 * step);
  const y = (n: number) => base - room * (high === low ? 0 : (n / 2 - low / 2) / (high / 2 - low / 2)), zero = y(0);
  for (let i = 0; i < count; i++) {
    const at = Math.floor(i * levels.length / count), level = levels[order ? order[at] : at];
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
    by: input(optional(array(union(number(), string(), boolean()))), null, "A number or text for each item to sort by, instead of the items themselves."),
  },
  outputs: () => ({
    sorted: output(array(itemOf(typeOf("list")), lengthOf(typeOf("list"))), "The list in its new order."),
    order: output(array(number(), lengthOf(typeOf("list"))), "The old index of each item, in the new order."),
  }),
  execute({ list, by, way }) {
    const keys = by === undefined ? list : by;
    if (!list || !keys || !keys.every(sortable)) return null;
    mustMatch(["List", "By"], list, keys);
    const order = orderOf(keys, way);
    return { sorted: order.map(i => list[i]), order };
  },
  display({ list, by, way }, { order }) {
    const type = typeOf("list"), preview = !type && by === undefined, values = preview ? example : list, sorted = preview ? orderOf(example, way) : order as readonly number[] | null;
    const count = values?.length ?? 0, pitch = Math.min(66, (width - 2 * edge) / Math.max(1, count)), opacity = preview ? 0.48 : 1;
    const place = (i: number) => width / 2 + (i + 0.5 - count / 2) * pitch;
    const panel = canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!values || !count) return p.show(null, 0, 0, width, height);
      if (count <= few) {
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
      if (!sorted || !keys.every(sortable)) return p.show(null, 0, 0, width, height);
      const scale = scaleOf(keys, sorted, way), drawn = Math.min(count, 48);
      bars(p, scale, null, 50, "quiet");
      bars(p, scale, sorted, 146, "cable");
      for (let k = 0; k < drawn; k++) {
        const i = Math.floor((k + 0.5) * count / drawn);
        p.path(cord(place(sorted[i]), place(i), 52, 100), { stroke: "cable", opacity: 0.35 });
      }
      p.show(sorted.slice(0, 12).join("  ") + (count > 12 ? "  …" : ""), edge, rows.order - 10, width - 2 * edge, 20, { size: 12, align: "start", color: "quiet" });
    }).ports({ input: "list", at: rows.list / height }).ports({ input: "by", at: rows.by / height })
      .ports({ output: "sorted", at: rows.sorted / height }).ports({ output: "order", at: rows.order / height });
    return plate(panel, field("way", { label: "" }));
  },
});
