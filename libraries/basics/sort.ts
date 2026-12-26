import { any, array, boolean, choice, input, instruments, literal, node, number, output, string, ui, union, withGaps, type Kind, type Table, type Tools, setting, optional, typeOf } from "@gemma/core";
import { itemOf, lengthOf, mustMatch } from "@gemma/core/internal.ts";
import { cord, cordColors, example } from "./lists.ts";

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
  const last = order.findLast(at => keys[at] !== null) ?? order[0], ends = [order[0], last];
  if (!ends.some(at => typeof keys[at] === "string")) return { levels: keys, ends: ends.map(at => Number(keys[at])) };
  const levels: Key[] = keys.map(() => null);
  order.forEach((at, i) => { if (keys[at] !== null) levels[at] = way === "Falling" ? order.length - i : i + 1; });
  return { levels, ends: [0, order.length] };
}

function bars({ draw, line }: Tools, { levels, ends }: Scale, order: readonly number[] | null, base: number, color: string) {
  const room = 42, count = Math.min(98, levels.length), step = (width - 2 * edge) / count;
  const low = Math.min(0, ...ends), high = Math.max(0, ...ends), wide = (step - Math.min(1, 0.25 * step)).toFixed(2);
  let d = "";
  const y = (n: number) => base - room * (high === low ? 0 : (n / 2 - low / 2) / (high / 2 - low / 2)), zero = y(0);
  for (let i = 0; i < count; i++) {
    const at = Math.floor(i * levels.length / count), level = levels[order ? order[at] : at];
    if (level === null) continue;
    const top = y(Number(level));
    d += `M${(edge + i * step).toFixed(2)} ${Math.min(zero, top).toFixed(2)}h${wide}v${Math.max(1, Math.abs(top - zero)).toFixed(2)}h-${wide}Z`;
  }
  if (low < 0) line(edge, zero, width - edge, zero, "#59706f", 1);
  if (d) draw.path(d, { fill: color });
}

const { jack } = instruments, rows = { list: 21, by: 21 + jack, sorted: 129, order: 129 + jack }, height = 143 + jack;

interface Sorting { readonly list: readonly unknown[] | null; readonly kind: Kind; readonly by: readonly Key[] | null; readonly wired: boolean; readonly order: readonly number[] | null; readonly way: Way; readonly preview: boolean }
function face({ list, kind, by, wired, order, way, preview }: Sorting) {
  const { mint, low, tray, caption, travel } = instruments;
  const count = list?.length ?? 0, chips = count <= few, keyed = wired && chips;
  const from = chips ? keyed ? 32 + jack : 38 : 52, to = chips ? 112 : 100;
  const room = (width - 2 * edge) / Math.max(count, 1), pitch = chips ? Math.min(66, room) : room;
  const place = (i: number) => width / 2 + (i + 0.5 - count / 2) * pitch;
  const ends = order && chips ? order.map((at, i) => travel(`end:${at}`, place(i))) : [];
  const card = { width: pitch - 4, height: 27 };
  const labels = chips && list ? [
    ...list.map((value, i) => ({ value, x: place(i), y: rows.list, ...card })),
    ...(order ?? []).map((at, i) => ({ value: list[at], x: ends[i], y: rows.sorted, ...card })),
  ] : [];
  return tray(width, height, labels, kind, p => {
    p.opening(0, 0, width, height, { fill: "#232d31" });
    if (!count) return p.note("—");
    p.note(!order && !wired && "Sort by what?", { y: 95.5 });
    if (keyed && by) by.forEach((key, i) => p.text(caption(key, { bare: pitch < 40, letters: 4 }), place(i), rows.by + 4, key === null ? low : mint, 11, "middle", pitch - 3));
    if (!order) return;
    const keys = by ?? list;
    if (!chips && keys?.every(sortable)) {
      const scale = scaleOf(keys, order, way);
      bars(p, scale, null, 50, "#7f9599");
      bars(p, scale, order, 146, mint);
    }
    const drawn = Math.min(count, 48);
    const cords = Array.from({ length: drawn }, (_, k) => {
      const i = Math.floor((k + 0.5) * count / drawn);
      return cord(place(order[i]), chips ? ends[i] : place(i), from, to);
    });
    if (chips) {
      p.path(cords.join(""), "#00000070", 5.4);
      cords.forEach((line, i) => p.path(line, cordColors[order[i] % cordColors.length], 3.4));
    } else p.path(cords.join(""), mint + "48", 1);
    if (chips) order.forEach((at, i) => p.text(String(at), ends[i], rows.order + 4, cordColors[at % cordColors.length], 13));
    else {
      const names = order.slice(0, 12).map(String);
      let line = names[0];
      for (const name of names.slice(1)) if ((line + name).length < 24) line += "  " + name;
      p.text(line + "  …", edge + 2, rows.order + 4, low, 12, "start", width - 2 * edge);
    }
  }, p => {
    if (preview) p.veil();
    p.lip(0, 0, width, height);
  });
}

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
    by: input(optional(array(union(number(), string(), boolean(), literal(null)))), null, "A number or text for each item to sort by, instead of the items themselves."),
  },
  outputs: () => ({
    sorted: output(array(itemOf(typeOf("list")), lengthOf(typeOf("list"))), "The list in its new order."),
    order: output(array(number(), lengthOf(typeOf("list"))), "The old index of each item, in the new order."),
  }),
  execute({ inputs: { list, by }, config }) {
    const keys = by === undefined ? list : by;
    if (!list || !keys || !keys.every(sortable)) return null;
    mustMatch(["List", "By"], list, keys);
    const order = orderOf(keys, config.way);
    return { sorted: withGaps(order.map(i => list[i])), order };
  },
  display(context) {
    const { ports: { list, by }, config: { way } } = context, preview = !list.connected && !by.connected;
    const shown = preview ? { list: example, kind: number(), order: orderOf(example, way) } : { list: list.value, kind: itemOf(list.shape), order: context.outputs.order };
    const panel = face({ ...shown, by: by.connected ? by.value : null, wired: by.connected, way, preview });
    return [
      instruments.mount(ui.fixed(width, height, panel), { list: rows.list, by: rows.by }, { sorted: rows.sorted, order: rows.order }),
      ui.select("way"),
    ];
  },
});
