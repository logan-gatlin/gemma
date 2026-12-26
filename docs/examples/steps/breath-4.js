import { number, ui } from "@gemma/core";

export default {
  name: "Breath",
  outputs: { level: number() },
  execute() {
    const minutes = performance.now() / 1000 / 60;
    return { level: 0.5 - 0.5 * Math.cos(2 * Math.PI * 12 * minutes) };
  },
  display() {
    return [ui.readout({ output: "level" })];
  },
};
