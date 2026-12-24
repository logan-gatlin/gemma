import { any, array, instruments, isDimension, number, ui, variadic } from "@gemma/core";

const isObject = x => x !== null && typeof x === "object";
const isLength = x => x === "*" || typeof x === "number" || isDimension(x);

function join(a, b) {
  if (isLength(a) && isLength(b)) return a === b ? a : "*";
  if (!isObject(a) || !isObject(b)) return a === b ? a : undefined;
  if (typeof a.literal === "number") return a.literal === b.literal ? a : undefined;
  const keys = Object.keys(a);
  if (Array.isArray(a) !== Array.isArray(b) || keys.length !== Object.keys(b).length) return;
  const pairs = keys.map(key => [key, Object.hasOwn(b, key) ? join(a[key], b[key]) : undefined]);
  if (pairs.some(([, value]) => value === undefined)) return;
  return Array.isArray(a) ? pairs.map(([, value]) => value) : Object.fromEntries(pairs);
}

function carried(shape) {
  if (shape.union) return shape.union.flatMap(carried);
  if (shape.literal === undefined) return [shape];
  return shape.literal === null ? [] : [typeof shape.literal];
}

const names = { number: ["a number", "numbers"], string: ["text", "texts"], boolean: ["a boolean", "booleans"] };

function label(shape, many = 0) {
  if (shape.items) return (many ? "lists of " : "a list of ") + label(shape.items, 1);
  return names[shape]?.[many] ?? (typeof shape === "string" ? shape : Object.keys(shape)[0]);
}

function itemShape(shapes, connected) {
  let type, first;
  Object.keys(shapes).forEach((name, i) => {
    if (!connected.includes(name)) return;
    for (const shape of carried(shapes[name])) {
      if (shape === "any") continue;
      const both = type === undefined ? shape : join(type, shape);
      if (both === undefined) throw first === i
        ? `Item ${i + 1} can be ${label(type)} or ${label(shape)}. A list holds one type.`
        : `Item ${i + 1} is ${label(shape)}, but item ${first + 1} is ${label(type)}. A list holds one type.`;
      first ??= i;
      type = both;
    }
  });
  return type ?? (connected.length ? any() : number());
}

export default {
  name: "List",
  inputs: { in: variadic(any()) },
  labels: { inputs: { in: "Item" }, outputs: { value: "List" } },
  outputs: ({ shapes, connected }) => ({
    value: array(itemShape(shapes, connected), Object.keys(shapes).length),
  }),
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
