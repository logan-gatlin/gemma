import { input, number, output, ui } from "@gemma/core";

export default {
  name: "So Far",
  description: "The average of all numbers that came in so far",
  accent: "#7fd8b4",
  remembers: true,
  inputs: { value: input(number(), null, "The next number.") },
  outputs: { average: output(number(), "The average of all numbers so far.") },
  execute({ inputs: { value }, previous, saveState }) {
    if (value === null) return null;
    const last = previous?.state ?? { sum: 0, count: 0 };
    const { sum, count } = { sum: last.sum + value, count: last.count + 1 };
    saveState({ sum, count });
    return { average: sum / count };
  },
  display: () => [
    ui.ports(ui.readout({ output: "average" }), { input: "value", output: "average" }),
  ],
};
