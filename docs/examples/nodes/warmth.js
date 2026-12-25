import { color, gp, input, instruments, number, output, ui } from "@gemma/core";

const cold = [0.05, 0.2, 0.9], warm = [1, 0.3, 0.05];

export default {
  name: "Warmth",
  description: "A color between cold blue and warm orange",
  inputs: { warmth: input(number(), 0.5, "How warm the color is, from 0 to 1.") },
  outputs: { color: output(color(3), "The color for that warmth.") },
  execute({ inputs: { warmth } }) {
    if (warmth === null) return null;
    return { color: cold.map((from, i) => from + (warm[i] - from) * warmth) };
  },
  display({ output }) {
    const made = output("color");
    const fill = made ? instruments.colorHex(made) : "#00000000";
    return [
      ui.ports(ui.fill({ height: 48 }, gp.div().sizeFull().rounded(4).bg(fill)), {
        output: "color",
      }),
      ui.number("warmth", { min: 0, max: 1, step: 0.01 }),
    ];
  },
};
