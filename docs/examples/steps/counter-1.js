import { boolean, input, instruments, number, ui } from "@gemma/core";

export default {
  name: "Counter",
  remembers: true,
  inputs: { add: input(boolean(), false, "Counts one more when this turns on.") },
  outputs: { count: number() },
  execute({ previous }) {
    const count = previous?.outputs.count ?? 0;
    return { count: count + 1 };
  },
  display: () => [
    ui.readout({ output: "count" }),
    instruments.springKeys([[ui.hold("add"), "Add"]]),
  ],
};
