import { createPoints, input, number, output, points, ui, vector } from "@gemma/core";

const columns = { position: vector(3), color: vector(3), scale: number() };

export default {
  name: "Spiral",
  description: "Dots that wind around an axis",
  accent: "#8cc8ff",
  inputs: {
    count: input(number(), 400, "How many dots there are."),
    turns: input(number(), 5, "How often the line goes around."),
  },
  outputs: { places: output(points(columns, "place"), "One place for each dot.") },
  execute({ inputs: { count, turns } }) {
    if (count === null || turns === null) return null;
    const position = [], color = [], scale = [];
    for (let i = 0; i < count; i++) {
      const part = i / count, angle = 2 * Math.PI * turns * part, far = 200 * part;
      position.push(far * Math.cos(angle), 300 * part - 150, far * Math.sin(angle));
      color.push(1, 0.4 + 0.5 * part, 0.2);
      scale.push(2 + 6 * part);
    }
    return { places: createPoints(columns, { position, color, scale }) };
  },
  display({ output }) {
    return [
      ui.ports(ui.readout(output("places")?.length ?? "—"), { output: "places" }),
      ui.number("count", { min: 0, max: 10000, step: 1, format: "integer" }),
      ui.number("turns", { min: 0, step: 0.1 }),
    ];
  },
};
