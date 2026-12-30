import type { Kind, Several } from "@gemma/core";
import { received, typeOf } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";
import { chip, jackets } from "./lists.ts";

type Row<T> = {
  /** One item of the list. */
  in: Several<T | null>;
};
type Result<T> = {
  /** All items as one list, from top to bottom. */
  value: readonly (T | null)[];
};

const width = 212, pitch = 47;

function loom(items: readonly unknown[], types: readonly (Kind | undefined)[]) {
  const n = items.length, height = Math.max(1, n) * pitch, y = height / 2;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (!n) return p.show("[ ]", 0, 0, width, height, { color: "cable", size: 20 });
    const step = Math.min(4.6, 26 / n), thick = Math.min(4.4, step + 1), span = (n - 1) * step + thick;
    items.forEach((value, i) => {
      const from = (i + 0.5) * pitch, to = y + (i - (n - 1) / 2) * step;
      p.path(`M6 ${from}H13M65 ${from}H70C118 ${from} 106 ${to} 154 ${to}H206`, { stroke: value == null ? "#59656a" : jackets[i % jackets.length], width: thick, lift: 1.5 });
      chip(p, value, 39, from, 52, 27, types[i]);
    });
    for (const x of [160, 188]) p.rect(x, y - span / 2 - 2, 6, span + 4, { fill: "steel", radius: 2, lift: 1 });
  });
}

export default class List<T> {
  static meta = {
    name: "List",
    description: "Join values into a list, from top to bottom",
    tags: ["array", "numbers", "colors", "texts", "combine", "join", "join geometry"],
    icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 3.5h2.6q3.6 0 3.6 5.5q0 5.5-3.6 5.5H1.8M1.8 9h14.4m-3.4-3.2L16.2 9l-3.4 3.2"/>
    </svg>`,
    accent: "#ffc476",
  };

  execute(given: readonly Row<T>[]): Result<T>[] {
    return given.map(({ in: items }) => ({ value: received("value", items.map(item => item ?? null)) }));
  }

  display({ in: items }: Row<T>) {
    const types = typeOf("in") ?? {};
    const panel = loom(items, Object.values(types)).ports({ output: "value", label: "List" }).ports({ input: "in", at: 1 });
    items.forEach((_, i) => panel.ports({ input: "in" + i, label: items.length > 1 ? "Item " + i : "Item", at: (i + 0.5) / items.length }));
    return plate(panel);
  }
}
