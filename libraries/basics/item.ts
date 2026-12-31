import { type Color, type Kind, type Step, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { itemOf, plugged, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { belt, middle, row, tall, width } from "./belt.ts";
import { chip, chipWidth, example } from "./lists.ts";

const top = 50, height = top + tall, low = top + row, high = 23;

type Row<T> = {
  /** The list to take from. */
  list: readonly T[] | Vector2 | Vector3 | Vector4 | Color;
  /** Which item to take, counted from 0. */
  index: Step<1>;
};

type Result<T> = {
  /** The item at that index. */
  item: T;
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

  execute({ list, index }: Row<T>): Result<T> | undefined {
    const item = list[Math.floor(index)];
    if (item !== undefined) return { item: item as T };
  }

  display({ list, index }: Partial<Row<T>>, output?: Result<T>) {
    const { item } = output ?? {};
    const kind = itemOf(typeOf<Kind>("list")), preview = !plugged("list"), values = preview ? example : list ?? [], count = values.length;
    const place = index === undefined ? null : Math.max(-1, Math.min(count, Math.floor(index))), result = preview && place !== null ? values[place] : item;
    const pitch = chipWidth(kind, values[0]) + 6, driven = plugged("index");
    const panel = canvas(width, height, p => {
      if (result !== undefined) p.path([[middle + 44, high], [width, high]], { stroke: preview ? "faint" : "#58cdb5", width: 2.4 });
      else if (place === null || place < 0 || place >= count) chip(p, null, middle, high, 88, 36);
      belt(p, top, { list: values, kind, place, pitch, preview, color: driven ? "cable" : "hand", lift: low - high });
    }).ports({ input: "list", at: low / height }).ports({ output: "item", at: high / height });
    if (count > 1 && index !== undefined && !driven) panel.cursor("ew-resize").onDrag(({ dx }) => ({
      index: !dx ? index : Math.max(0, Math.min(count - 1, Math.round(index - dx / pitch))),
    }));
    return plate(panel, field("index"));
  }
}
