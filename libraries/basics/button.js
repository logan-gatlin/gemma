import { boolean, instruments, ui } from "@gemma/core";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path fill="currentColor" stroke="none" d="M2 5.5Q2 2 6 2h6q4 0 4 3.5V7H2Z"/>
    <path d="M6.5 7v5m5-5v5M2 16v-4h14v4Z"/>
  </svg>`,
  accent: "#82bfff",
  housing: "pedal",
  name: "Button", description: "True while the button is pressed",
  tags: ["gate", "trigger", "manual"],
  config: { pressed: false },
  outputs: { value: boolean() },
  labels: { outputs: { value: "Pressed" } },
  execute: ({ config }) => ({ value: config.pressed }),
  display({ config }) {
    return [ui.ports(instruments.trigger("pressed", config.pressed), { output: "value" })];
  },
};
