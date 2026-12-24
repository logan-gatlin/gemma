import { any, boolean, instruments, number, role, union, variadic } from "@gemma/core";
import { signalUI } from "./display.js";

const isCase = name => name.startsWith("case");
const rows = ports => Object.keys(ports).filter(isCase);

function latch(config) {
  return typeof config.index === "number" ? "case" + config.index : config.index;
}

function selected(names, latched, wired, read) {
  if (!wired) return names.includes(latched) ? latched : names.find(name => read(name) != null);
  const index = read("index");
  const n = typeof index === "boolean" ? Number(index) : index;
  return Number.isSafeInteger(n) && n >= 0 ? names[n] : undefined;
}

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 4h10M2 14h4M12 4v10M12 9h4"/><circle cx="6" cy="14" r="1.3"/>
  </svg>`,
  accent: signalUI.logic,
  name: "Switch", description: "Select by index or use the first non-null value",
  tags: ["select", "if", "condition", "branch", "choice", "index", "coalesce", "fallback", "seed"],
  config: { index: null, choices: [null, null] },
  validate: {
    index: value => value === null || (Number.isSafeInteger(value) && value >= 0) ||
      (typeof value === "string" && /^case(0|[1-9][0-9]*)$/.test(value)),
    choices: values => Array.isArray(values) && values.length >= 2 && values.every(v => v === null),
  },
  inputs: {
    index: role("override", union(boolean(), number())),
    case: variadic(any(), { items: "choices", min: 2 }),
  },
  outputs({ shapes, connected }) {
    const cases = rows(shapes).filter(key => connected.includes(key)).map(key => shapes[key]);
    return { value: cases.length > 1 ? union(...cases) : cases[0] ?? any() };
  },
  execute({ config, inputs, connected, forward }) {
    const name = selected(rows(inputs), latch(config), connected.includes("index"), key => inputs[key]);
    return name == null ? null : forward(name, "value");
  },
  actions: {
    slide({ config, inputNames, connected, y }) {
      if (connected.includes("index")) return {};
      const names = inputNames.filter(isCase);
      const stop = Math.min(names.length, Math.floor(y * (names.length + 1)));
      const index = names[stop - 1] ?? null;
      return latch(config) === index ? {} : { index };
    },
  },
  display(context) {
    const { config, ports } = context;
    const names = rows(ports);
    const latched = latch(config);
    const read = name => ports[name].value;
    const active = selected(names, latched, ports.index.connected, read);
    return [
      instruments.selector(context, names, active, names.includes(latched), read),
      instruments.addInput("case"),
    ];
  },
};
