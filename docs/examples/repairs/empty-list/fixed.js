import { array, number, ui } from "@gemma/core";

export default {
  name: "Average",
  inputs: { numbers: array(number()) },
  outputs: { average: number() },
  execute({ inputs: { numbers } }) {
    if (!numbers?.length) return null;
    return { average: numbers.reduce((sum, n) => sum + n, 0) / numbers.length };
  },
  display: ({ output }) => [ui.readout(output("average"))],
};
