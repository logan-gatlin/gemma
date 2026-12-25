import { input, number, ui } from "@gemma/core";

export default {
  name: "Tank",
  inputs: { water: input(number(), 30), size: input(number(), 80) },
  outputs: { full: number() },
  execute({ inputs: { water, size } }) {
    if (water === null || size === null) return null;
    if (size <= 0) throw "A tank needs a size above 0";
    return { full: water / size };
  },
  display: [
    ui.number("water", { min: 0, unit: "l" }),
    ui.number("size", { min: 1, unit: "l" }),
    ui.readout({ output: "full" }, { format: "percentage" }),
  ],
};
