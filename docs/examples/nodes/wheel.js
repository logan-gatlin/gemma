import { number, output, ui } from "@gemma/core";

export default {
  name: "Wheel",
  description: "How far a wheel rolls in one turn",
  accent: "#83aaff",
  config: { radius: 35 },
  validate: { radius: number() },
  outputs: { way: output(number(), "How far it rolls, in centimeters.") },
  execute: ({ config }) => ({ way: 2 * Math.PI * config.radius }),
  actions: {
    across: ({ value }) => ({ radius: value / 2 }),
  },
  display({ config: { radius } }) {
    const rules = { unit: "cm", min: 0, step: 1 };
    return [
      ui.number("radius", rules),
      ui.number("radius", { ...rules, label: "Diameter", from: 2 * radius, action: "across" }),
      ui.readout({ output: "way" }, { unit: "cm" }),
    ];
  },
};
