import { color, input, instruments, number, output, ui } from "@gemma/core";

const cold = [0.05, 0.2, 0.9], warm = [1, 0.3, 0.05];

function strip(colors, chosen) {
  return instruments.screen(60, ({ draw, width }) => {
    const wide = (width - 12) / colors.length;
    colors.forEach((color, i) => {
      if (!color) return;
      const grow = i === chosen ? 8 : 0, fill = instruments.colorHex(color);
      draw.rect(6 + i * wide, 14 - grow, wide - 2, 32 + 2 * grow, { fill });
    });
  });
}

export default {
  name: "Heat Strip",
  description: "A color between cold blue and warm orange, shown beside all others",
  accent: "#ff9d5c",
  inputs: { warmth: input(number(), 0.5, "How warm the color is, from 0 to 1.") },
  outputs: { color: output(color(3), "The color for that warmth.") },
  all: ["color"],
  execute({ inputs: { warmth } }) {
    if (warmth === null) return null;
    return { color: cold.map((from, i) => from + (warm[i] - from) * warmth) };
  },
  display({ allOutputs, item }) {
    return [
      ui.ports(strip(allOutputs.color, item), { output: "color" }),
      ui.number("warmth", { min: 0, max: 1, step: 0.01 }),
    ];
  },
};
