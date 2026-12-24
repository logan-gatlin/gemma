import { any, boolean, input, instruments, role } from "@gemma/core";
import { signalUI } from "./display.js";

export default {
  name: "Sample", housing: "meter", accent: signalUI.memory,
  description: "Store the current input when Trigger goes high",
  tags: ["capture", "sample and hold", "edge", "memory", "state", "timestamp", "time"],
  stateful: true,
  inputs: { value: any(), trigger: role("required", input(boolean(), false)) },
  outputs: ({ shapes }) => ({ value: shapes.value }),
  labels: { outputs: { value: "Stored" } },
  execute({ inputs, previous }) {
    const rising = inputs.trigger === true && previous?.inputs.trigger !== true;
    return { value: rising ? inputs.value : previous?.outputs.value ?? null };
  },
  display({ ports, output }) {
    return [instruments.sampler(ports.value.value, ports.trigger.value, output("value"))];
  },
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 4h14.4M4.4 4v11.4l1.6-1.5 1.5 1.5L9 13.9l1.5 1.5 1.5-1.5 1.6 1.5V4M7 8.4h4"/>
  </svg>`,
};
