import { input, number, output, ui } from "@gemma/core";

export default {
  name: "Double",
  description: "Twice the number that comes in",
  inputs: { value: input(number(), null, "The number to double.") },
  outputs: { result: output(number(), "Twice as much.") },
  execute({ value }) {
    if (value === null) return null;
    return { result: 2 * value };
  },
  display({ outputs }) {
    return [ui.ports(ui.readout(outputs.result), { input: "value", output: "result" })];
  },
};
