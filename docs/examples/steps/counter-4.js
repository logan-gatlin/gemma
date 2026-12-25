import { boolean, input, instruments, number, ui } from "@gemma/core";

export default {
  name: "Counter",
  remembers: true,
  inputs: {
    add: input(boolean(), null, "Counts one more when this turns on."),
    reset: input(boolean(), false, "Goes back to 0 while this is on."),
  },
  outputs: { count: number() },
  execute({ inputs, previous, rises }) {
    const count = previous?.outputs.count ?? 0;
    return { count: inputs.reset ? 0 : count + (rises("add") ? 1 : 0) };
  },
  display: [
    ui.ports(ui.readout({ output: "count" }), { input: "add", output: "count" }),
    instruments.springKeys([[ui.hold("reset"), "Reset"]]),
  ],
};
