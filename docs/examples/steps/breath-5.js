import { input, number, ui } from "@gemma/core";

export default {
  name: "Breath",
  inputs: { pace: input(number(), 12) },
  outputs: { level: number() },
  execute({ pace }) {
    if (pace === null) return null;
    const minutes = performance.now() / 1000 / 60;
    return { level: 0.5 - 0.5 * Math.cos(2 * Math.PI * pace * minutes) };
  },
  display() {
    return [ui.readout({ output: "level" }), ui.number("pace")];
  },
};
