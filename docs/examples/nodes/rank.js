import { array, input, memo, number, output, ui } from "@gemma/core";

const sorted = memo(numbers => numbers.toSorted((a, b) => a - b));

export default {
  name: "Rank",
  description: "The number at a place of a list, counted from the smallest one",
  inputs: {
    numbers: input(array(number()), null, "The numbers, in any order."),
    place: input(number(), 1, "Which one. 1 is the smallest."),
  },
  outputs: { value: output(number(), "The number at this place.") },
  execute({ inputs: { numbers, place } }) {
    if (!numbers?.length || place === null) return null;
    return { value: sorted(numbers)[place - 1] ?? null };
  },
  display({ outputs }) {
    return [
      ui.ports(ui.readout(outputs.value), { input: "numbers", output: "value" }),
      ui.number("place", { format: "integer", min: 1, step: 1 }),
    ];
  },
};
