import { input, now, number, output, ui } from "@gemma/core";

export default {
  name: "Swing",
  description: "A number that swings from -1 to 1 once a second",
  inputs: { time: input(number(), null, "The moment to show, in seconds.", { role: "optional" }) },
  outputs: { swing: output(number(), "A number from -1 to 1.") },
  execute({ inputs, connected }) {
    const own = !connected.includes("time");
    const seconds = own ? now() : inputs.time;
    if (seconds === null) return null;
    return { swing: Math.sin(2 * Math.PI * seconds) };
  },
  display({ output }) {
    return [ui.ports(ui.readout(output("swing")), { input: "time", output: "swing" })];
  },
};
