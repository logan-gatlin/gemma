import { number, output, input, optional } from "@gemma/core";

export default {
  name: "Budget",
  description: "Add numbers that are typed here or come from a cable",
  inputs: { cost: i => input(i < 1 ? number() : optional(number()), 0, "A number to add.") },
  outputs: { total: output(number(), "All numbers together.") },
  execute({ inputs: { cost } }) {
    if (cost.includes(null)) return null;
    return { total: cost.reduce((total, one) => total + one) };
  },
};
