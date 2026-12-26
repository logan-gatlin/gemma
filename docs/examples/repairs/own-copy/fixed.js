import { array, number, ui } from "@gemma/core";

export default {
  name: "Smallest First",
  inputs: { numbers: array(number()) },
  outputs: { sorted: array(number()) },
  execute({ numbers }) {
    if (numbers === null) return null;
    return { sorted: [...numbers].sort((a, b) => a - b) };
  },
  display: ({ outputs }) => [ui.readout(outputs.sorted?.join("  "))],
};
