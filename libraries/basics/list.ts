import { any, array, choice, number, output, vector, type Kind, setting, input, optional, union, typeOf } from "@gemma/core";
import { inWords, node, received } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { chip, common, jackets } from "./lists.ts";

const kinds = ["List", "Vector"] as const;

const listed = (): readonly (Kind | undefined)[] => Object.values(typeOf("in") ?? {});
function itemType(types: readonly (Kind | undefined)[]) {
  const type = common(types, (a, b) => a.at === b.at
    ? `Item ${b.at} can be ${inWords(a.type)} or ${inWords(b.type)}`
    : `Item ${b.at} is ${inWords(b.type)}, but item ${a.at} is ${inWords(a.type)}. Use Record for different types`);
  return type ?? (types.length ? any() : number());
}

const width = 212, pitch = 47;
const axisOf = (i: number, count: number) => count > 4 ? "Item " + i : "XYZW"[i];

function loom(items: readonly unknown[]) {
  const n = items.length, height = Math.max(1, n) * pitch, y = height / 2, types = listed();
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

export default node({
  name: ({ kind }) => kind,
  settings: { kind: setting(choice(...kinds), "List") },
  inputs: ({ kind }) => ({
    in: (i, count) => kind === "Vector" ? input(i < 2 ? number() : optional(number()), 0, "One number of the vector.", { label: axisOf(i, count) })
      : input(optional(union(any(), array(any()))), null, "One item of the list.", { label: count > 1 ? "Item " + i : "Item" }),
  }),
  outputs({ kind, ...own }) {
    const types = listed(), value = kind === "Vector" ? vector(Object.keys(own).length) : array(itemType(types), types.length);
    return { value: output(value, "All items as one list, from top to bottom.", { label: kind }) };
  },
  execute({ in: wires, kind }) {
    const value = Object.values(wires).map(item => item ?? null);
    if (kind === "Vector") return value.includes(null) ? null : { value };
    return { value: received("value", value) };
  },
  whole({ kind }) { return kind === "Vector" ? "each" : null; },
  display({ in: wires, kind }) {
    const choice = field("kind", { label: "" });
    if (kind === "Vector") return plate(choice, field("in", { step: 1 }).ports({ output: "value" }));
    const names = Object.keys(wires), panel = loom(Object.values(wires)).ports({ output: "value" }).ports({ input: "in", at: 1 });
    names.forEach((input, i) => panel.ports({ input, at: (i + 0.5) / names.length }));
    return plate(choice, panel);
  },

  description: "Join values of one type into a list. Use Record for different types",
  tags: ["array", "numbers", "vector", "colors", "texts", "combine", "join", "components", "combine xyz", "join geometry"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3.5h2.6q3.6 0 3.6 5.5q0 5.5-3.6 5.5H1.8M1.8 9h14.4m-3.4-3.2L16.2 9l-3.4 3.2"/>
  </svg>`,
  accent: "#ffc476",
});
