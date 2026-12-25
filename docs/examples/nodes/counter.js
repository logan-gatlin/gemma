import { boolean, input, instruments, number, output, ui } from "@gemma/core";

export default {
  name: "Counter",
  description: "Count how often a signal turns on",
  accent: "#61e3c2",
  stateful: true,
  inputs: {
    add: input(boolean(), null, "Counts one more when this turns on."),
    reset: input(boolean(), false, "Goes back to 0 while this is on."),
  },
  outputs: { count: output(number(), "How often it turned on.") },
  execute({ inputs, previous, rises, rest }) {
    rest();
    const count = previous?.outputs.count ?? 0;
    return { count: inputs.reset ? 0 : count + (rises("add") ? 1 : 0) };
  },
  display: [
    ui.ports(ui.readout(ui.output("count")), { input: "add", output: "count" }),
    instruments.springKeys([[ui.hold("reset"), "Reset"]]),
  ],
};
