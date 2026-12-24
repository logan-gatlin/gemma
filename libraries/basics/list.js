import { any, array, choice, instruments, number, ui, variadic, vector, withGaps } from "@gemma/core";
import { common, describe } from "./lists.js";

const kinds = ["List", "Vector"];

function itemShape(shapes, connected) {
  const wired = Object.entries(shapes).map(([name, shape]) => connected.includes(name) ? shape : undefined);
  const type = common(wired, (a, b) => a.first === b.at
    ? `Item ${b.at} can be ${describe(a.type)} or ${describe(b.type)}`
    : `Item ${b.at} is ${describe(b.type)}, but item ${a.first} is ${describe(a.type)}`);
  return type ?? (connected.length ? any() : number());
}

export default {
  name: "List",
  config: { kind: "List" },
  validate: { kind: choice(...kinds) },
  inputs: ({ config }) => ({ in: variadic(config.kind === "Vector" ? number() : any()) }),
  labels: ({ config }) => ({ inputs: { in: "Item" }, outputs: { value: config.kind } }),
  outputs({ shapes, connected, config }) {
    const count = Object.keys(shapes).length;
    return { value: config.kind === "Vector" ? vector(count) : array(itemShape(shapes, connected), count) };
  },
  execute({ inputs, config }) {
    const value = Object.values(inputs);
    return config.kind === "Vector" && value.includes(null) ? null : { value: withGaps(value) };
  },
  display({ ports, config }) {
    const wires = Object.entries(ports), add = instruments.addInput("in");
    const loom = wires.reduce((part, [input], i) => ui.ports(part, { input, at: (i + 0.5) / wires.length }),
      instruments.loom(wires.map(([, { value }]) => value !== null), config.kind === "Vector"));
    return [ui.column([ui.ports(loom, { output: "value" }), instruments.bank("kind", kinds), add], { gap: "normal" })];
  },

  description: "Join values of one type into a list",
  tags: ["array", "vector", "numbers", "colors", "texts", "combine", "join", "components"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 3.5h2.6q3.6 0 3.6 5.5q0 5.5-3.6 5.5H1.8M1.8 9h14.4m-3.4-3.2L16.2 9l-3.4 3.2"/>
  </svg>`,
  accent: "#ffc476",
};
