import { input, number, output, ui } from "@gemma/core";

export default {
  name: "Root",
  description: "The square root of a number",
  inputs: { value: input(number(), 9, "The number to take the root of.") },
  outputs: { root: output(number(), "The number that gives Value when squared.") },
  execute({ inputs: { value } }) {
    if (value === null) return null;
    if (value < 0) throw "A number below 0 has no root";
    return { root: Math.sqrt(value) };
  },
  display({ error, output }) {
    return [ui.readout(error ?? output("root")), ui.number("value")];
  },
};
