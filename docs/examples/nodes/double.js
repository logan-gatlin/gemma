import { input, number, output, ui } from "@gemma/core";

export default {
  name: "Double",
  description: "Twice the number that comes in",
  inputs: { value: input(number(), null, "The number to double.") },
  outputs: { result: output(number(), "Twice as much.") },
  execute({ inputs }) {
    if (inputs.value === null) return null;
    return { result: 2 * inputs.value };
  },
  display({ output }) {
    return [ui.ports(ui.readout(output("result")), { input: "value", output: "result" })];
  },
};
