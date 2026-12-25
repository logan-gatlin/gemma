import { color, input, instruments, number, output, ui } from "@gemma/core";
import { drawing, ellipse, measure, path, together } from "@gemma/graphics";

function row(string, gap, size) {
  const { length, at } = measure(string);
  const count = Math.min(2000, 1 + Math.floor(length / gap));
  const places = Array.from({ length: count }, (_, i) => at(i * gap));
  return places.filter(Boolean).map(({ position }) =>
    ellipse({ position, width: size, height: size }));
}

export default {
  name: "Beads",
  description: "A string of beads along a path",
  accent: "#ff8fb1",
  inputs: {
    path: input(path(), null, "The string."),
    gap: input(number(), 60, "How far it is from one bead to the next."),
    size: input(number(), 40, "How wide a bead is."),
    color: input(color(), [0.9, 0.3, 0.5], "The color of the beads."),
  },
  outputs: { drawing: output(drawing(), "The beads.") },
  execute({ inputs: { path, gap, size, color } }) {
    if (!path || !color || gap === null || size === null) return null;
    if (gap <= 0) throw "The gap must be above 0";
    const beads = together(row(path, gap, size));
    return { drawing: { layers: [{ path: beads, fill: color }] } };
  },
  display(context) {
    const { drawing } = context.outputs;
    const count = drawing?.layers[0].path.contours.length;
    const beads = ui.readout(count === undefined ? "—" : `${count} beads`);
    return [
      ui.ports(beads, { input: "path", output: "drawing" }),
      ui.number("gap", { min: 1, step: 1 }),
      ui.number("size", { min: 0, step: 1 }),
      ui.ports(instruments.colorField(context, "color"), { input: "color" }),
    ];
  },
};
