import { boolean, input, instruments, number, role } from "@gemma/core";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 4v10M7 4v10M11 4v10M15 4v10M1 13L17 5"/>
  </svg>`,
  accent: "#61e3c2",
  housing: "meter",
  name: "Counter", description: "Count how often a signal turns on, until reset",
  tags: ["add", "rise", "count", "reset"],
  stateful: true,
  inputs: { count: boolean(), reset: role("optional", input(boolean(), false)) },
  outputs: { value: number() },
  labels: { outputs: { value: "Total" } },
  execute({ inputs, previous, rises, rest }) {
    rest();
    const count = previous?.outputs.value ?? 0;
    return { value: inputs.reset ? 0 : count + (rises("count") ? 1 : 0) };
  },
  display({ output }) {
    const total = instruments.readout(output("value"), {
      width: 166, height: 72, inset: 12, size: 38, format: "integer", color: instruments.ivory,
    });
    return [instruments.mount(total, { count: 14, reset: 14 + instruments.jack }, { value: 36 })];
  },
};
