import { boolean, choice, input, instruments, number, ui } from "@gemma/core";

const tests = ["<", "≤", "=", "≠", "≥", ">"];
export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 13.5a7.2 7.2 0 0 1 14 0M4 16.2h10M9 13.5l3.4-6"/>
  </svg>`,
  accent: "#c5acff",
  housing: "meter",
  name: "Compare", description: "Compare numbers or test a threshold",
  tags: ["condition", "less", "greater", "equal"],
  inputs: {
    a: number(), b: number(), op: input(choice(...tests), ">"),
  },
  outputs: { value: boolean() },
  execute({ inputs: { a, b, op } }) {
    if (a === null || b === null || op === null) return null;
    return { value: [a < b, a <= b, a === b, a !== b, a >= b, a > b][tests.indexOf(op)] };
  },
  display(context) {
    const { a, b } = context.ports, op = instruments.sample(context, "op");
    const rows = ["a", "b"].map(key => instruments.operand(key, key.toUpperCase(), { height: 45.5 }));
    return [
      instruments.circuit(rows, () => ui.ports(
        instruments.balance(a.value, b.value, context.output("value"), op), { output: "value" })),
      instruments.bank("op", tests),
    ];
  },
};
