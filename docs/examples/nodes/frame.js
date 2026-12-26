import { choice, input, number, output, ui, setting } from "@gemma/core";

export default {
  name: "Frame",
  description: "The height that belongs to a width",
  settings: { sides: setting(choice("Square", "Free"), "Square") },
  inputs: ({ sides }) => ({
    width: input(number(), 100, "How wide it is."),
    ...sides === "Free" && { ratio: input(number(), 1.5, "How much wider than high it is.") },
  }),
  outputs: { height: output(number(), "How high it is.") },
  execute({ inputs: { width, ratio }, config }) {
    if (width === null) return null;
    if (config.sides === "Square") return { height: width };
    if (ratio === null) return null;
    if (ratio === 0) throw "The ratio must not be 0";
    return { height: width / ratio };
  },
  display({ outputs }) {
    return [
      ui.select("sides"),
      ui.number("width", { min: 0 }),
      ui.number("ratio", { min: 0.1 }),
      ui.ports(ui.readout(outputs.height), { output: "height" }),
    ];
  },
};
