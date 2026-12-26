import { boolean, input, instruments, number, ui } from "@gemma/core";

export default {
  name: "Counter",
  inputs: { add: input(boolean(), false, "Counts one more when this turns on.") },
  outputs: { count: number() },
  execute({ add }, { add: before, count = 0 }) {
    return { count: count + (add && before === false ? 1 : 0) };
  },
  display: () => [
    ui.readout({ output: "count" }),
    instruments.springKeys([[ui.hold("add"), "Add"]]),
  ],
};
