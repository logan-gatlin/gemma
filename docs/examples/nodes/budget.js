import { number, output, input, optional } from "@gemma/core";

export default {
  name: "Budget",
  description: "Add numbers that are typed here or come from a cable",
  inputs: { cost: i => input(i < 1 ? number() : optional(number()), 0, "A number to add.") },
  outputs: { total: output(number(), "All numbers together.") },
  execute({ cost }) {
    if (Object.values(cost).includes(null)) return null;
    return { total: Object.values(cost).reduce((total, one) => total + one) };
  },
};
