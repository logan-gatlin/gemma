import { input, number, output, ui } from "@gemma/core";

export default {
  name: "Later",
  description: "Twice the number that came in a while ago",
  delay: "wait",
  inputs: {
    value: input(number(), null, "The number to double."),
    wait: input(number(), 1, "How much later it comes out, in seconds."),
  },
  outputs: { value: output(number(), "Twice the number, later.") },
  execute({ inputs }) {
    if (inputs.value === null) return null;
    return { value: 2 * inputs.value };
  },
  display({ output }) {
    return [
      ui.ports(ui.readout(output("value")), { input: "value", output: "value" }),
      ui.number("wait", { min: 0, format: "duration" }),
    ];
  },
};
