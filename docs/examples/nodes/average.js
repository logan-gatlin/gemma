import { array, input, number, output, ui } from "@gemma/core";

export default {
  name: "Average",
  description: "The number in the middle of all numbers of a list",
  inputs: { numbers: input(array(number()), null, "The numbers to average.") },
  outputs: { average: output(number(), "The sum divided by the count.") },
  execute({ inputs: { numbers } }) {
    if (!numbers?.length) return null;
    let sum = 0;
    for (const number of numbers) sum += number;
    return { average: sum / numbers.length };
  },
  display({ output }) {
    return [
      ui.ports(ui.readout(output("average")), { input: "numbers", output: "average" }),
    ];
  },
};
