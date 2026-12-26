import { input, number, output, ui, optional } from "@gemma/core";

export default {
  name: "Swing",
  description: "A number that swings from -1 to 1 once a second",
  inputs: { time: input(optional(number()), null, "The moment to show, in seconds.") },
  outputs: { swing: output(number(), "A number from -1 to 1.") },
  execute({ time = performance.now() / 1000 }) {
    if (time === null) return null;
    return { swing: Math.sin(2 * Math.PI * time) };
  },
  display({ outputs }) {
    return [ui.ports(ui.readout(outputs.swing), { input: "time", output: "swing" })];
  },
};
