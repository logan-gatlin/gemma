import { boolean, input, instruments, number, role } from "@gemma/core";
import { signalUI } from "./display.js";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 4v10M7 4v10M11 4v10M15 4v10M1 13L17 5"/>
  </svg>`,
  accent: signalUI.memory,
  housing: "meter",
  name: "Counter", description: "Count low-to-high transitions until reset",
  tags: ["add", "rise", "count", "reset"],
  stateful: true,
  inputs: { count: boolean(), reset: role("optional", input(boolean(), false)) },
  outputs: { value: number() },
  labels: { outputs: { value: "Total" } },
  execute({ inputs, previous }) {
    const count = previous?.outputs.value ?? 0;
    const rising = inputs.count === true && previous?.inputs.count !== true;
    return { value: inputs.reset ? 0 : count + (rising ? 1 : 0) };
  },
  display({ output }) {
    const face = instruments.counter(output("value"));
    return [instruments.mount(face, { count: 17, reset: 51 }, { value: 34 })];
  },
};
