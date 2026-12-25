import { input, number, ui } from "@gemma/core";

export default {
  name: "Half",
  inputs: { value: input(number(), 10) },
  outputs: { half: number() },
  execute({ inputs: { value } }) {
    if (value === null) return null;
    return { result: value / 2 };
  },
  display: ({ output }) => [ui.readout(output("half")), ui.number("value")],
};
