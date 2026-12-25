import { input, number, output, ui } from "@gemma/core";

export default {
  name: "Standby",
  description: "Give another number while nothing comes in",
  inputs: {
    value: input(number(), null, "The number to pass on."),
    standby: input(number(), 50, "The number to give while Value brings nothing."),
  },
  outputs: { result: output(number(), "Value, or else Standby.") },
  execute({ inputs }) {
    return { result: inputs.value ?? inputs.standby };
  },
  display({ output }) {
    return [
      ui.ports(ui.readout(output("result")), { input: "value", output: "result" }),
      ui.number("standby"),
    ];
  },
};
