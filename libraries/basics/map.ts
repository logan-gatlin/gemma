import { gp, type Kind, type Node } from "@gemma/core";
import { diagram, itemOf, typeOf } from "@gemma/core/internal.ts";
import { canvas, field, plate, type Pen } from "@gemma/ui";
import { chip } from "./lists.ts";

const height = 47, y = height / 2, ink = "#b4c9ca";

function chips(p: Pen, left: number, room: number, items: readonly unknown[] | undefined, count: number, lit: number, kind?: Kind) {
  if (!count) return p.show(items ? "[ ]" : null, left, 0, room, height, { color: ink });
  const more = count > 3, shown = Math.min(count, 3), pitch = (room - (more ? 15 : 0)) / shown;
  const first = Math.max(0, (lit < 0 ? count - 1 : lit) - shown + 1);
  if (more) p.show("…", left, 0, 14, height, { color: ink });
  for (let i = first; i < first + shown; i++) {
    const x = left + room - (first + shown - i - 0.5) * pitch, w = pitch - 5;
    if (items) chip(p, items[i], x, y, w, 27, kind);
    else p.rect(x - w / 2, y - 13.5, w, 27, { stroke: "#526769", radius: 3 });
    if (i === lit) p.rect(x - w / 2 - 1, y - 14.5, w + 2, 29, { stroke: "hand", width: 2, radius: 4 });
  }
}

type Row<T> = {
  /** The items to send through the node, in order. */
  list: readonly T[];
};

type Result<U> = {
  /** The results in order, skipping items that gave no result. */
  list: U[];
};

export default class Map<T, U> {
  static meta = {
    name: "Map",
    accent: "#8fc7ff",
    description: "Run a node on each item of a list and collect the results",
    tags: ["list", "array", "each", "apply", "loop", "transform", "iterate"],
    icon: `<svg viewBox="0 0 18 18" fill="currentColor">
      <path d="M2 2h4v4H2zM7 2h4v4H7zM12 2h4v4h-4z"/>
      <path d="M4 8v2M9 8v2M14 8v2" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/>
      <path d="M2 12h4v4H2zM7 12h4v4H7zM12 12h4v4h-4z" fill="#61e3c2"/>
    </svg>`,
  };
  step?: Node<{ item: T; index?: number }, { result: U }>;

  execute({ list }: Row<T>): Result<U> | undefined {
    const { step } = this;
    if (!step) return;
    const results: U[] = [];
    let index = 0;
    try {
      for (; index < list.length; index++) {
        const value = step.execute({ item: list[index], index })?.result;
        if (value !== undefined) results.push(value);
      }
    } catch (error) {
      diagram({ failed: index });
      throw error;
    }
    return { list: results };
  }

  display({ list }: Partial<Row<T>>, output?: Result<U>) {
    const kind = itemOf(typeOf<Kind>("list")), count = list?.length ?? 0;
    const room = this.step ? 153 : 102, middle = room + 24, width = middle * 2;
    const glass = canvas(width, height, p => p.rect(0, 0, width, height, "glass")).absolute().inset(0).width("100%");
    const items = canvas(width, height, p => {
      chips(p, 7, room, list, count, this.step ? output ? count - 1 : diagram<{ failed: number }>()?.failed ?? -1 : -1, kind);
      p.path(`M${middle - 8} 23.5h16m-6-5 6 5-6 5`, { stroke: ink, width: 2 });
      chips(p, middle + 17, room, output?.list, output?.list.length ?? count, (output?.list.length ?? 0) - 1);
    });
    const strip = gp.div().relative().center().size("100%", height).minWidth(width).children([glass, items]).ports({ input: "list", output: "list" });
    return plate(strip, field("step"));
  }
}
