import { all, any, array, input, number, output, type Kind, type Numbers, typeOf, union } from "@gemma/core";
import { itemOf, node } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { belt, middle, row, tall, width } from "./belt.ts";
import { chip, chipWidth, example } from "./lists.ts";

const top = 50, height = top + tall, low = top + row, high = 23;
type List = readonly unknown[] | null;
const vector = { type: "vector", items: number() } as Kind<Numbers>;
const at = (list: List, position: number | null) => list && position !== null ? list[Math.floor(position)] ?? null : null;

export default node({
  whole: "each",
  name: "Item", accent: "#8fc7ff",
  description: "Take one item out of a list by its index",
  tags: ["element", "position", "pick", "select", "get", "nth", "lookup", "slice", "reorder", "choose", "shuffle", "blue", "array", "list", "red", "green", "rgb", "channel", "separate xyz", "first", "last", "index"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
    <path d="M1.8 11h3.6v4.6H1.8zM12.6 11h3.6v4.6h-3.6z"/><path d="M6.6 2.4h4.8v5.4H6.6z" fill="currentColor"/>
  </svg>`,
  inputs: {
    list: input(union(vector, array(any())), null, "The list to take from."),
    index: input(number({ step: 1 }), 0, "Which item to take, counted from 0."),
  },
  outputs: () => ({ item: output(itemOf(typeOf("list")), "The item at that index.") }),
  execute: ({ list, index }) => ({ item: at(list, index) }),
  display({ list, index }, { item }) {
    const type = typeOf<Kind>("list"), kind = itemOf(type), preview = !type, values = preview ? example : list ?? [], count = values.length;
    const place = index === null ? null : Math.max(-1, Math.min(count, Math.floor(index))), result = preview ? at(values, index) : item;
    const indices = all()[0].index, taken = new Set(Array.isArray(indices) ? indices.filter(Number.isFinite).map(Math.floor) : [place]);
    const pitch = chipWidth(kind, values[0]) + 6, driven = typeOf("index");
    const panel = canvas(width, height, p => {
      if (result != null) p.path([[middle + 44, high], [width, high]], { stroke: preview ? "faint" : "#58cdb5", width: 2.4 });
      else if (place === null || place < 0 || place >= count) chip(p, null, middle, high, 88, 36);
      belt(p, top, { list: values, kind, place, pitch, preview, color: driven ? "cable" : "hand", taken, lift: low - high });
    }).ports({ input: "list", at: low / height }).ports({ output: "item", at: high / height });
    if (count > 1 && index !== null && !driven) panel.cursor("ew-resize").onDrag({
      index: ({ dx }) => !dx ? index : Math.max(0, Math.min(count - 1, Math.round(index - dx / pitch))),
    });
    return plate(panel, field("index"));
  },
});
