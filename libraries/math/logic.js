import { boolean, choice, input, instruments } from "@gemma/core";

const ops = ["AND", "OR", "XOR", "NOT"];
export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 4.5h4v9h-4M5.5 9h3"/><circle cx="12.7" cy="9" r="4.2" fill="currentColor" stroke="none"/>
  </svg>`,
  accent: "#c5acff",
  name: "Logic", description: "Combine true and false signals, or flip one",
  tags: ["boolean", "and", "or", "xor", "not"],
  inputs: {
    a: boolean(), b: boolean(), op: input(choice(...ops), "AND"),
  },
  when: { b: { op: ["AND", "OR", "XOR"] } },
  outputs: { value: boolean() },
  labels: { inputs: { op: "Operation" }, outputs: { value: "Result" } },
  execute({ inputs: { a, b, op } }) {
    if (a === null || op === null || (op !== "NOT" && b === null)) return null;
    return { value: { AND: a && b, OR: a || b, XOR: a !== b, NOT: !a }[op] };
  },
  display(context) {
    const op = instruments.sample(context, "op");
    return [
      instruments.pilot({ a: context.ports.a.value, b: context.ports.b.value, result: context.output("value"), op }),
      instruments.bank("op", ops),
    ];
  },
};
