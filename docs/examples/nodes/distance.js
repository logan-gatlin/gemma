import { input, number, output, ui, vector } from "@gemma/core";

export default {
  name: "Distance",
  description: "How far two places are from each other",
  inputs: {
    from: input(vector(2), [0, 0], "The first place."),
    to: input(vector(2), [30, 40], "The second place."),
  },
  outputs: { distance: output(number(), "The length of the straight line between them.") },
  execute({ inputs: { from, to } }) {
    if (from === null || to === null) return null;
    return { distance: Math.hypot(to[0] - from[0], to[1] - from[1]) };
  },
  display: () => [
    ui.vector("from", ["X", "Y"], { step: 1 }),
    ui.vector("to", ["X", "Y"], { step: 1 }),
    ui.readout({ output: "distance" }),
  ],
};
