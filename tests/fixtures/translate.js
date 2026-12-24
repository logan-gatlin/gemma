import { array, struct, ui, vector } from "@gemma/core";

const Positioned = struct({ position: vector(3) });

export default {
  name: "Translate",
  config: { offset: [1, 0, 0] },
  validate: { offset: vector(3) },
  inputs: { points: array(Positioned) },
  outputs: ({ shapes }) => ({ translated: shapes.points }),
  display: [ui.row(["x", "y", "z"].map((label, i) => ui.number("offset", { path: [i], label })))],
  execute({ inputs, config }) {
    if (inputs.points === null) return null;
    const translated = inputs.points.map(point => ({
      ...point,
      position: point.position.map((x, i) => x + config.offset[i]),
    }));
    return { translated };
  },
};
