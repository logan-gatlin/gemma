import { number, output, variadic } from "@gemma/core";

export default {
  name: "Budget",
  description: "Add numbers that are typed here or come from a cable",
  inputs: { cost: variadic(number(), 0, "A number to add.", { min: 1 }) },
  outputs: { total: output(number(), "All numbers together.") },
  execute({ inputs }) {
    const costs = Object.values(inputs);
    if (costs.includes(null)) return null;
    return { total: costs.reduce((total, cost) => total + cost) };
  },
};
