import { all, type Color, type Kind, type Step, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { itemOf, plugged, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { belt, middle, row, tall, width } from "./belt.ts";
import { chip, chipWidth, example } from "./lists.ts";

const top = 50, height = top + tall, low = top + row, high = 23;
const at = <T>(list: readonly T[] | null, position: number | null) => list && position !== null ? list[Math.floor(position)] ?? null : null;

type Row<T> = {
  /** The list to take from. */
  list: readonly (T | null)[] | Vector2 | Vector3 | Vector4 | Color | null;
  /** Which item to take, counted from 0. */
  index: Step<1> | null;
};

type Result<T> = {
  /** The item at that index. */
  item: T | null;
};

export default class Item<T> {
  static meta = {
    name: "Item",
    accent: "#8fc7ff",
    description: "Take one item out of a list by its index",
    tags: ["element", "position", "pick", "select", "get", "nth", "lookup", "slice", "reorder", "choose", "shuffle", "blue", "array", "list", "red", "green", "rgb", "channel", "separate xyz", "first", "last", "index"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round">
      <path d="M1.8 11h3.6v4.6H1.8zM12.6 11h3.6v4.6h-3.6z"/><path d="M6.6 2.4h4.8v5.4H6.6z" fill="currentColor"/>
    </svg>`,
  };
  index: Step<1> = 0;

  execute(given: readonly Row<T>[]): Result<T>[] {
    return given.map(({ list, index }) => ({ item: at<unknown>(list, index) as T | null }));
  }

  display({ list, index }: Row<T>) {
    const view = all<Item<T>>(), { item } = view.outputs[view.index] ?? {};
    const kind = itemOf(typeOf<Kind>("list")), preview = !plugged("list"), values = preview ? example : list ?? [], count = values.length;
    const place = index === null ? null : Math.max(-1, Math.min(count, Math.floor(index))), result = preview ? at<unknown>(values, index) : item;
    const taken = new Set<number>();
    for (const { index } of view.inputs) if (index !== null) taken.add(Math.floor(index));
    const pitch = chipWidth(kind, values[0]) + 6, driven = plugged("index");
    const panel = canvas(width, height, p => {
      if (result != null) p.path([[middle + 44, high], [width, high]], { stroke: preview ? "faint" : "#58cdb5", width: 2.4 });
      else if (place === null || place < 0 || place >= count) chip(p, null, middle, high, 88, 36);
      belt(p, top, { list: values, kind, place, pitch, preview, color: driven ? "cable" : "hand", taken, lift: low - high });
    }).ports({ input: "list", at: low / height }).ports({ output: "item", at: high / height });
    if (count > 1 && index !== null && !driven) panel.cursor("ew-resize").onDrag(({ dx }) => ({
      index: !dx ? index : Math.max(0, Math.min(count - 1, Math.round(index - dx / pitch))),
    }));
    return plate(panel, field("index"));
  }
}
