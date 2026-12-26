import { instruments, node, number, output, ui, setting } from "@gemma/core";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M7 2 5 16M13 2l-2 14M3 6h13M2 12h13"/>
  </svg>`,
  name: "Number",
  settings: { value: setting(number(), 0) },
  outputs: { value: output(number(), "The number on the node.") },
  execute: ({ config: { value } }) => ({ value }),
  display: context => [ui.ports(instruments.encoder(context, "value"), { output: "value" })],
  description: "A number that you set", tags: ["scalar", "constant", "value", "type", "parameter", "fixed", "knob", "slider", "input"],
});
