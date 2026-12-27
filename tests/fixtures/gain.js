import { gp, input, number } from "@gemma/core";
import { field, plate } from "@gemma/ui";

export default {
  name: "Metered Gain",
  inputs: { signal: input(number(), 4), gain: input(number(), 1) },
  outputs: { result: number() },
  execute: ({ signal, gain }) => ({ result: signal * gain }),
  display({ gain }) {
    return plate(field("signal"), gp.canvas(({ draw, width, height }) => {
      draw.rect(0, 0, width, height, { radius: 5, fill: "#171b22" });
      draw.rect(0, 0, width * Math.min(1, gain / 2), height, { radius: 5, fill: "#61e3c2" });
    }, { width: 212, height: 28 }).ports({ input: "gain" }), field(">result"),
    gp.text("Reset gain").onPress({ gain: ({ shift }) => shift ? 0 : 1 }));
  },
};
