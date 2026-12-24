import { any, input, instruments, number, ui } from "@gemma/core";
import { signalUI } from "./display.js";

export default {
  accent: signalUI.timing,
  name: "Delay", description: "Delay changes by the specified milliseconds, rounded up to whole simulation steps",
  tags: ["wait", "feedback", "milliseconds", "transport"],
  delay: "ms",
  inputs: { value: any(), ms: input(number(), 100) },
  labels: { inputs: { ms: "Delay" } },
  validate: { ms: x => Number.isFinite(x) && x >= 0 },
  outputs: ({ shapes }) => ({ value: shapes.value }),
  execute: ({ forward }) => forward("value"),
  display: context => [
    ui.ports(instruments.hourglass(context), { input: "value", output: "value" }),
    instruments.number(context, "ms", { compact: true, min: 0, format: "duration" }),
  ],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 2h12M3 16h12M4.5 2v2.5L9 9l4.5-4.5V2M4.5 16v-2.5L9 9l4.5 4.5V16M7 14h4"/>
  </svg>`,
};
