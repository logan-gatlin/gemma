import { any, boolean, equalValues, instruments, ui } from "@gemma/core";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
    <path d="M3 6h12M3 12h12"/>
  </svg>`,
  accent: "#c5acff",
  name: "Equals", description: "Test whether two values match",
  tags: ["equal", "compare", "choice", "condition"],
  inputs: { a: any(), b: any() },
  outputs: { value: boolean() },
  execute: ({ inputs: { a, b } }) => a === null || b === null ? null : { value: equalValues(a, b) },
  display(context) {
    const rows = ["a", "b"].map(key => instruments.operand(key, key.toUpperCase()));
    return [instruments.circuit(rows, tracks =>
      ui.ports(instruments.equality(context.output("value"), tracks), { output: "value" }), { joined: true })];
  },
};
