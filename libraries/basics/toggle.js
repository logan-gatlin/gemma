import { boolean, instruments, ui } from "@gemma/core";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 3 2 7v6l4 4h6l4-4V7l-4-4"/>
    <path d="M6 8a3.6 3.6 0 1 0 6 0"/>
    <path d="M9 2v8" stroke-width="3"/>
  </svg>`,
  accent: "#82bfff",
  housing: "pedal",
  name: "Toggle",
  config: { value: false },
  outputs: { value: boolean() },
  labels: { outputs: { value: "On" } },
  execute: ({ config }) => ({ value: config.value }),
  display({ config }) {
    return [ui.ports(instruments.latchingSwitch("value", config.value), { output: "value" })];
  },
  description: "Toggle a true or false signal", tags: ["logic", "toggle", "switch"],
};
