import { boolean, input, instruments, number, ui } from "@gemma/core";

export default {
  name: "Counter",
  inputs: { add: input(boolean(), false, "Counts one more when this turns on.") },
  outputs: { count: number() },
  execute({ add }, { count = 0 }) {
    return { count: add === null ? count : count + 1 };
  },
  display: () => [
    ui.readout({ output: "count" }),
    instruments.springKeys([[ui.hold("add"), "Add"]]),
  ],
};
