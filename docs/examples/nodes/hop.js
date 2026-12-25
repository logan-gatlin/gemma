import { now, number, output, ui } from "@gemma/core";

export default {
  name: "Hop",
  description: "Jump between 20 and 80, once a second",
  outputs: { value: output(number(), "20 or 80.") },
  execute() {
    return { value: Math.floor(now()) % 2 ? 20 : 80 };
  },
  display({ output }) {
    return [ui.ports(ui.readout(output("value")), { output: "value" })];
  },
};
