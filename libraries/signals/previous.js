import { any, instruments, ui } from "@gemma/core";
import { signalUI } from "./display.js";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 2.5h15v13h-15ZM4 5v0M8 5v0M12 5v0M4 13v0M8 13v0M12 13v0M14.5 5v0M14.5 13v0"/>
    <path d="M12 9H6M8 7 6 9l2 2"/>
  </svg>`,
  accent: signalUI.memory,
  name: "Previous", description: "Remember the previous distinct value",
  stateful: true,
  inputs: { value: any() },
  outputs: ({ shapes }) => ({ value: shapes.value }),
  labels: { outputs: { value: "Previous" } },
  execute({ previous, changed }) {
    return { value: changed("value") ? previous.inputs.value : previous?.outputs.value ?? null };
  },
  display({ ports, output }) {
    const frame = instruments.memory(ports.value.value, output("value"));
    return [ui.ports(frame, { input: "value", output: "value" })];
  },
};
