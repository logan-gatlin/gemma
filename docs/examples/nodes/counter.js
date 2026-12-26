import { boolean, input, instruments, number, output, ui } from "@gemma/core";

export default {
  name: "Counter",
  description: "Count how often a signal turns on",
  accent: "#61e3c2",
  remembers: true,
  inputs: {
    add: input(boolean(), false, "Counts one more when this turns on."),
    reset: input(boolean(), false, "Goes back to 0 while this is on."),
  },
  outputs: { count: output(number(), "How often it turned on.") },
  execute({ inputs, previous, rises }) {
    const count = previous?.outputs.count ?? 0;
    return { count: inputs.reset ? 0 : count + (rises("add") ? 1 : 0) };
  },
  display: () => [
    ui.readout({ output: "count" }),
    instruments.springKeys([[ui.hold("add"), "Add"], [ui.hold("reset"), "Reset"]]),
  ],
};
