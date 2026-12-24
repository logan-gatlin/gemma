import { choice, input, instruments, number, ui } from "@gemma/core";

export default {
  name: "Pair",
  housing: "console",
  inputs: {
    a: input(number(), 1), b: input(number(), 2),
    mode: input(choice("Add", "Subtract"), "Add"),
  },
  outputs: { result: number() },
  execute({ inputs: { a, b, mode } }) {
    if (a == null || b == null || mode == null) return null;
    return { result: mode === "Add" ? a + b : a - b };
  },
  display() {
    return [
      ui.number("a"),
      ui.number("b"),
      instruments.bank("mode", ["Add", "Subtract"]),
      ui.readout(ui.output("result"), { label: "Result" }),
    ];
  },
};
