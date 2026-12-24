import { any, array, instruments, number, ui, variadic, vector } from "@gemma/core";
import { common, describe } from "./lists.js";

function itemShape(shapes, connected) {
  const wired = Object.entries(shapes).map(([name, shape]) => connected.includes(name) ? shape : undefined);
  const type = common(wired, (a, b) => a.first === b.at
    ? `Item ${b.at} can be ${describe(a.type)} or ${describe(b.type)}`
    : `Item ${b.at} is ${describe(b.type)}, but item ${a.first} is ${describe(a.type)}`);
  return type ?? (connected.length ? any() : number());
}

export default {
  name: "List",
  inputs: { in: variadic(any()) },
  labels: { inputs: { in: "Item" }, outputs: { value: "List" } },
  outputs({ shapes, connected }) {
    const item = itemShape(shapes, connected), count = Object.keys(shapes).length;
    return { value: item === "number" && count > 1 && count < 5 ? vector(count) : array(item, count) };
  },
  execute({ inputs }) {
    const value = Object.values(inputs);
    return value.includes(null) ? null : { value };
  },
  display({ ports }) {
    const wires = Object.entries(ports), add = instruments.addInput("in");
    const loom = wires.reduce((part, [input], i) => ui.ports(part, { input, at: (i + 0.5) / wires.length }),
      instruments.loom(wires.map(([, { value }]) => value !== null)));
    return [ui.column([ui.ports(loom, { output: "value" }), add], { gap: "normal" })];
  },

  description: "Join values of one type into a list",
  tags: ["array", "vector", "numbers", "colors", "texts", "combine", "join", "components"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3.5h2.6q3.6 0 3.6 5.5q0 5.5-3.6 5.5H1.8M1.8 9h14.4m-3.4-3.2L16.2 9l-3.4 3.2"/>
  </svg>`,
  accent: "#ffc476",
};
