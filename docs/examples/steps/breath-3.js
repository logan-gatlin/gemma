import { number, ui } from "@gemma/core";

export default {
  name: "Breath",
  outputs: { level: number() },
  execute() {
    return { level: 0.5 };
  },
  display() {
    return [ui.readout({ output: "level" })];
  },
};
