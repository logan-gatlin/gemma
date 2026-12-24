import { any, boolean, input, instruments } from "@gemma/core";
import { signalUI } from "./display.js";

export default {
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M6 3H2v4m10-4h4v4M2 11v4h4m10-4v4h-4M7 7v4m4-4v4"/>
  </svg>`,
  accent: signalUI.memory,
  name: "Hold", description: "Sample a value while enabled, otherwise keep it",
  tags: ["capture", "latch", "sample"],
  stateful: true,
  retainOnDisconnect: "value",
  inputs: { value: any(), enabled: input(boolean(), false) },
  outputs: ({ shapes }) => ({ value: shapes.value }),
  labels: { inputs: { enabled: "Open" } },
  execute({ inputs, connected, previous, rest }) {
    rest();
    const wasEnabled = connected.includes("enabled") ? previous?.inputs.enabled : previous?.config.enabled;
    const capture = inputs.enabled && (connected.includes("value") || !wasEnabled);
    return { value: capture ? inputs.value : previous?.outputs.value ?? null };
  },
  display: context => [instruments.latch(context)],
};
