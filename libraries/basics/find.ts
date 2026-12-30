import { all, type Kind } from "@gemma/core";
import { itemOf, equalValues, plugged, typeOf } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { belt, middle, row, tall, width } from "./belt.ts";
import { chip, chipWidth, example } from "./lists.ts";

const height = 116, slot = 90;

type List = readonly unknown[] | null;
function find(list: List, value: unknown) {
  if (!list || value === null) return null;
  const at = typeof value === "object" ? list.findIndex(item => equalValues(item, value)) : list.indexOf(value);
  return at < 0 ? null : at;
}

type Row = {
  /** The list to search. */
  list: readonly unknown[] | null;
  /** Wire the value to find from Text or Number. */
  value: unknown;
};

type Result = {
  /** Where the value first appears, counted from 0. */
  index: number | null;
};

export default class Find {
  static meta = {
    name: "Find",
    accent: "#8fc7ff",
    description: "Tell at which index a list has a value",
    tags: ["search", "position", "where", "contains", "includes", "lookup", "match", "array", "list", "index"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="7.6" cy="7.6" r="5.2"/><path d="M11.6 11.6l4.4 4.4M7.6 5.4v4.4M6.4 6.2l1.2-.8"/>
    </svg>`,
  };

  execute(given: readonly Row[]): Result[] {
    return given.map(({ list, value }) => ({ index: find(list, value) }));
  }

  display({ list, value }: Row) {
    const view = all<Find>(), { index } = view.outputs[view.index] ?? {};
    const preview = !plugged("list") && !plugged("value"), kind = itemOf(typeOf<Kind>("list"));
    const values = preview ? example : list ?? [], wanted = preview ? example[1] : value, place = preview ? 1 : index ?? null;
    const pitch = 6 + chipWidth(kind, wanted ?? values[0]);
    return plate(canvas(width, height, p => {
      belt(p, 0, { list: values, kind, pitch, place, preview, color: "cable", dim: wanted != null });
      p.path([[0, slot], [middle - 36, slot]], { stroke: wanted == null || preview ? "faint" : "#ffb45f", width: 2.4 });
      if (place != null) p.path([[middle, tall], [middle, slot - 15]], { stroke: preview ? "faint" : "#58cdb5", width: 2 });
      chip(p, wanted, middle, slot, 72, 30, kind, preview ? 0.48 : 1);
      p.show(place, width - 56, slot - 15, 56, 30, { fill: "glass", size: 16, color: preview ? "quiet" : "cable" });
    }).ports({ input: "list", at: row / height }).ports({ input: "value", output: "index", at: slot / height }));
  }
}
