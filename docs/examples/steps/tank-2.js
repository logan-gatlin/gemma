import { input, number, ui } from "@gemma/core";

export default {
  name: "Tank",
  inputs: { water: input(number({ unit: "l" }), 30), size: input(number({ unit: "l" }), 80) },
  outputs: { full: number() },
  execute({ inputs: { water, size } }) {
    if (water === null || size === null) return null;
    if (size <= 0) throw "A tank needs a size above 0";
    return { full: water / size };
  },
  display: () => [
    ui.number("water", { min: 0 }),
    ui.number("size", { min: 1 }),
    ui.readout({ output: "full" }, { format: "percentage" }),
  ],
};
