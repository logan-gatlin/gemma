import { any, array, input, instruments, itemOf, number, ui, union, vector } from "@gemma/core";
import { example } from "./lists.js";

const width = 212, height = 112, middle = width / 2, row = 76;
const pitchOf = (list, kind) => instruments.chipWidth(list, kind) + 6;
const at = (list, position) => list && position !== null ? list[Math.floor(position)] ?? null : null;

function face(list, kind, position, taken, result, driven, preview) {
  const { mint, amber, low, dim, tray, travel } = instruments, count = list?.length ?? 0;
  const pitch = pitchOf(list, kind), chip = pitch - 6, reach = 0.5 * width / pitch + 0.6;
  const place = position === null ? null : Math.max(-1, Math.min(count, Math.floor(position)));
  const roll = travel("roll", place ?? 0), shown = [], numbers = [];
  for (let i = Math.max(0, Math.ceil(roll - reach)); i <= Math.min(count - 1, roll + reach); i++) {
    const x = middle + (i - roll) * pitch, near = place === null ? 0 : Math.max(0, 1 - Math.abs(i - roll)), up = near * near * (3 - 2 * near);
    shown.push({ value: list[i], x, y: row - 53 * up, width: chip + (88 - chip) * up, height: 27 + 9 * up, lift: 1 + 2 * up, opacity: preview ? 1 - 0.6 * up : 1 });
    numbers.push([x, i]);
  }
  shown.sort((a, b) => a.width - b.width);
  const color = driven ? mint : amber, side = chip / 2 + 2;
  return tray(width, height, shown, kind, p => {
    p.opening(0, 50, width, 62, { fill: "#222c30" });
    if (count) p.draw.rect(middle - chip / 2 - 1, row - 14.5, chip + 2, 29, { radius: 4, fill: "#0b1113" });
    if (result !== null) p.trace(`M${middle + 40} 23H${width}`, preview ? dim : mint, 2.4);
    else p.draw.rect(middle - 44, 5, 88, 36, { radius: 3, stroke: "#8b969a", strokeWidth: 1.4 });
  }, p => {
    if (preview) p.veil({ y: 50, height: 62 });
    p.lip(0, 50, width, 62, { ends: 16 });
    for (const [x, i] of numbers) {
      if (x > 12 && x < width - 12) p.text(x, 104, String(i), taken.has(i) ? color : low, 10);
      if (taken.has(i) && i !== place) p.line(x - chip / 2 + 3, 93, x + chip / 2 - 3, 93, color, 2);
    }
    if (!count) p.note("—", { y: row });
    else if (place !== null) p.path(`M${middle - side} ${row - 9}v-6.5h7m${2 * side - 14} 0h7v6.5M${middle - side} ${row + 9}v6.5h7m${2 * side - 14} 0h7v-6.5`, color, 2);
  });
}

export default {
  name: "Item", accent: "#8fc7ff",
  description: "Take one item out of a list by its index",
  tags: ["position", "element", "pick", "select", "choose", "get", "nth", "lookup", "slice", "reorder", "shuffle", "array", "list", "red", "green", "blue", "rgb", "channel", "separate xyz"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 11h3.6v4.6H1.8zM12.6 11h3.6v4.6h-3.6z"/><path d="M6.6 2.4h4.8v5.4H6.6z" fill="currentColor"/>
  </svg>`,
  inputs: {
    list: [union(vector(), array(any())), "The list to take from."],
    index: input(number(), 0, "Which item to take, counted from 0."),
  },
  all: ["index"],
  outputs: ({ shapes }) => ({ item: [itemOf(shapes.list), "The item at that index."] }),
  execute: ({ inputs: { list, index } }) => ({ item: at(list, index) }),
  actions: {
    roll({ start, inputs, connected, data: { pitch }, dx }) {
      const list = connected.includes("list") ? inputs.list : example;
      return !dx || !list?.length ? {} : { index: Math.max(0, Math.min(list.length - 1, Math.round(start.index - dx / pitch))) };
    },
  },
  display(context) {
    const { list, index } = context.ports, value = instruments.sample(context, "index"), free = !index.connected;
    const taken = new Set((free ? [value] : index.all).filter(n => n !== null).map(Math.floor));
    const [values, kind, item] = list.connected ? [list.value, itemOf(list.shape), context.output("item")] : [example, number(), at(example, value)];
    const row = face(values, kind, value, taken, item, !free, !list.connected);
    if (values?.length > 1) row.cursor("ew-resize").onDrag(free && ui.action("roll", { pitch: pitchOf(values, kind) }), { follows: true });
    return [
      instruments.mount(ui.fixed(width, height, row), { list: 76 }, { item: 23 }),
      ui.number("index", { format: "integer", step: 1 }),
    ];
  },
};
