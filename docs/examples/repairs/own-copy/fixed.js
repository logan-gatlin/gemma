import { array, number, ui } from "@gemma/core";

export default {
  name: "Smallest First",
  inputs: { numbers: array(number()) },
  outputs: { sorted: array(number()) },
  execute({ inputs }) {
    if (inputs.numbers === null) return null;
    return { sorted: [...inputs.numbers].sort((a, b) => a - b) };
  },
  display: ({ output }) => [ui.readout(output("sorted")?.join("  "))],
};
