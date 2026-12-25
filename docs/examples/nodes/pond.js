import { input, number, output, transforms, ui } from "@gemma/core";
import { bounds, drawing, rectangle, transformed } from "@gemma/graphics";

export default {
  name: "Pond",
  description: "A drawing that stands at the water, and its mirror image in it",
  accent: "#6db8ff",
  inputs: {
    drawing: input(drawing(), null, "What stands at the water."),
    depth: input(number(), 0.6, "How long the mirror image is, where 1 is as long as the drawing."),
  },
  outputs: { drawing: output(drawing(), "The drawing with the water.") },
  execute({ inputs: { drawing, depth } }) {
    if (!drawing || depth === null) return null;
    const box = bounds(drawing);
    if (!box) return { drawing };
    const [left, bottom, right, top] = box;
    const width = 1.4 * (right - left);
    const height = 1.1 * depth * (top - bottom);
    const position = [(left + right) / 2, bottom - height / 2];
    const water = {
      path: rectangle({ position, width, height }),
      fill: [0.1, 0.35, 0.55, 0.6],
    };
    const mirror = transforms.from({ scale: [1, -depth], pivot: [0, bottom] });
    const { layers } = transformed(drawing, mirror);
    const all = [...layers, water, ...drawing.layers];
    return { drawing: { layers: all } };
  },
  display({ outputs }) {
    const count = outputs.drawing?.layers.length;
    const layers = ui.readout(count === undefined ? "—" : `${count} layers`);
    return [
      ui.ports(layers, { input: "drawing", output: "drawing" }),
      ui.number("depth", { min: 0, max: 2, step: 0.05 }),
    ];
  },
};
