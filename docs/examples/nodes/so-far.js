import { input, number, output, ui } from "@gemma/core";

export default {
  name: "So Far",
  description: "The average of all numbers that came in so far",
  accent: "#7fd8b4",
  inputs: { value: input(number(), null, "The next number.") },
  outputs: { average: output(number(), "The average of all numbers so far.") },
  execute({ value }, { sum = 0, count = 0 }) {
    if (value === null) return null;
    return { average: (sum + value) / (count + 1), sum: sum + value, count: count + 1 };
  },
  display: () => [
    ui.ports(ui.readout({ output: "average" }), { input: "value", output: "average" }),
  ],
};
