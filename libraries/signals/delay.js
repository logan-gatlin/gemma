import { any, input, instruments, number, ui } from "@gemma/core";
import { hourglass } from "./hourglass.js";

export default {
  accent: "#ffbc73",
  name: "Delay", description: "Pass every change on after a time",
  tags: ["wait", "feedback", "later", "lag", "transport"],
  delay: "delay",
  inputs: { value: any(), delay: input(number(), 0.1) },
  outputs: ({ shapes }) => ({ value: shapes.value }),
  execute: ({ forward }) => forward("value"),
  display: context => [
    ui.ports(hourglass(context.delayCycle(1.2)), { input: "value", output: "value" }),
    instruments.number(context, "delay", { compact: true, min: 0, format: "duration" }),
  ],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 2h12M3 16h12M4.5 2v2.5L9 9l4.5-4.5V2M4.5 16v-2.5L9 9l4.5 4.5V16M7 14h4"/>
  </svg>`,
};
