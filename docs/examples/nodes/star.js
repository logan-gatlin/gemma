import { input, number, output, ui } from "@gemma/core";
import { path, polyline } from "@gemma/graphics";

function corners(arms, size, depth) {
  return Array.from({ length: 2 * arms }, (_, i) => {
    const angle = Math.PI * (0.5 + i / arms);
    const far = i % 2 ? size * (1 - depth) : size;
    return [far * Math.cos(angle), far * Math.sin(angle)];
  });
}

export default {
  name: "Star",
  description: "A star with as many arms as you like",
  accent: "#ffc861",
  inputs: {
    arms: input(number(), 5, "How many arms it has."),
    size: input(number(), 300, "How far the arms reach from the middle."),
    depth: input(number(), 0.55, "How deep the notches are, from 0 to 1."),
  },
  outputs: { path: output(path(), "The outline of the star.") },
  execute({ inputs }) {
    if (Object.values(inputs).includes(null)) return null;
    const { arms, size, depth } = inputs;
    if (arms < 2) throw "A star needs at least two arms";
    const places = corners(Math.round(arms), size, depth);
    return { path: { contours: [polyline(places, true)] } };
  },
  display() {
    const arms = ui.number("arms", { min: 2, max: 30, step: 1, format: "integer" });
    return [
      ui.ports(arms, { input: "arms", output: "path" }),
      ui.number("size", { min: 0, step: 10 }),
      ui.number("depth", { min: 0, max: 1, step: 0.01 }),
    ];
  },
};
