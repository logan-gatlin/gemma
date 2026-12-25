import { choice, input, number, output, ui } from "@gemma/core";

export default {
  name: "Frame",
  description: "The height that belongs to a width",
  config: { sides: "Square" },
  validate: { sides: choice("Square", "Free") },
  inputs: {
    width: input(number(), 100, "How wide it is."),
    ratio: input(number(), 1.5, "How much wider than high it is."),
  },
  when: { ratio: ({ config }) => config.sides === "Free" },
  outputs: { height: output(number(), "How high it is.") },
  execute({ inputs: { width, ratio }, config }) {
    if (width === null) return null;
    if (config.sides === "Square") return { height: width };
    if (ratio === null) return null;
    if (ratio === 0) throw "The ratio must not be 0";
    return { height: width / ratio };
  },
  display({ output }) {
    return [
      ui.select("sides", { options: ["Square", "Free"] }),
      ui.number("width", { min: 0 }),
      ui.number("ratio", { min: 0.1 }),
      ui.ports(ui.readout(output("height")), { output: "height" }),
    ];
  },
};
