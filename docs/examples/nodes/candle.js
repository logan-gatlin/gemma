import { input, number, output, struct, ui, vector } from "@gemma/core";

const light = struct({
  color: vector(3), intensity: number(), toward: vector(3), position: vector(3), cone: number(),
}, "light");

export default {
  name: "Candle",
  description: "A warm light that flickers",
  accent: "#ffb45a",
  inputs: { position: input(vector(3), [120, 80, 120], "Where the flame is.") },
  outputs: { light: output(light, "The light, for Render.") },
  execute({ inputs: { position } }) {
    if (!position) return null;
    const time = performance.now() / 1000;
    const intensity = 1.5 + 0.2 * Math.sin(9 * time) + 0.1 * Math.sin(23 * time);
    const color = [1, 0.6, 0.25], toward = [0, 1, 0];
    return { light: { color, intensity, toward, position, cone: 360 } };
  },
  display({ outputs }) {
    const level = outputs.light?.intensity ?? null;
    return [
      ui.ports(ui.readout(level, { format: "percentage" }), { output: "light" }),
      ui.vector("position", ["X", "Y", "Z"], { step: 1 }),
    ];
  },
};
