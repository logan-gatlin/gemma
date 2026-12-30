import { all, type Kind } from "@gemma/core";
import { itemOf, plugged, typeOf } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { chip, cord, cordColors, example } from "./lists.ts";

const width = 212, height = 112, edge = 8, few = 6, rows = { list: 21, previous: 91 };

const shifted = <T>(list: readonly T[]) => list.map((_, i) => i ? list[i - 1] : null);

type Row<T> = {
  /** The list whose neighbors you want. */
  list: readonly (T | null)[] | null;
};

type Result<T> = {
  /** For each item, the one before it. */
  previous: readonly (T | null)[] | null;
};

export default class PreviousItem<T> {
  static meta = {
    name: "Previous Item",
    accent: "#8fc7ff",
    description: "Give each item of a list the one before it",
    tags: ["before", "last", "neighbor", "shift", "offset", "pairs", "difference", "delta", "connect points", "array", "list"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 9.2h5v5.4h-5z" fill="currentColor"/><path d="M11.2 9.2h5v5.4h-5zM4.3 6C5.4 2.6 11 2.2 13.2 5.4M13.6 2.6v3.2h-3.2"/>
    </svg>`,
  };

  execute(given: readonly Row<T>[]): Result<T>[] {
    return given.map(({ list }) => ({ previous: list && shifted(list) }));
  }

  display({ list }: Row<T>) {
    const view = all<PreviousItem<T>>(), { previous } = view.outputs[view.index] ?? {};
    const kind = itemOf(typeOf<Kind>("list")), wired = plugged("list"), values = wired ? list ?? [] : example, output = wired ? previous : shifted(example);
    const count = values.length, shown = count > few ? 5 : count, pitch = Math.min(66, (width - 2 * edge - (count > few ? 12 : 0)) / Math.max(shown, 1));
    const place = (i: number) => (count > few ? edge : (width - pitch * count) / 2) + pitch * (i + 0.5), opacity = wired ? 1 : 0.48;
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, height, "glass");
      if (!count) return p.show(null, 0, 0, width, height);
      p.rect(4, 4, width - 8, height - 8, {}, () => {
        for (let i = 0; i < shown; i++) {
          chip(p, values[i], place(i), rows.list, pitch - 4, 27, kind, opacity);
          chip(p, output?.[i], place(i), rows.previous, pitch - 4, 27, kind, opacity);
          p.path(cord(place(i), i === count - 1 ? width + 20 : place(i + 1), 38, 74), { stroke: cordColors[i], width: 3.4, lift: 1, opacity });
        }
      });
      if (count > shown) for (const y of Object.values(rows)) p.show("…", width - 20, y - 10, 15, 20, { color: "quiet" });
    }).ports({ input: "list", at: rows.list / height }).ports({ output: "previous", at: rows.previous / height }));
  }
}
