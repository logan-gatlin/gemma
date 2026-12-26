import { any, input, node, number, output, ui } from "@gemma/core";
import { hourglass } from "./hourglass.ts";

export default node({
  accent: "#ffbc73",
  name: "Delay", description: "Pass every change on after a time",
  tags: ["lag", "wait", "later", "transport", "feedback"],
  delay: "delay",
  inputs: {
    value: input(any(), null, "The value to delay."),
    delay: input(number(), 0.1, "How much later it comes out, in seconds."),
  },
  outputs: ({ shapes }) => ({ value: output(shapes.value, "The value as it was that long ago.") }),
  execute: ({ forward }) => ({ value: forward("value") }),
  display: context => [
    ui.ports(hourglass(context.delayCycle(1.2)), { input: "value", output: "value" }),
    ui.number("delay", { format: "duration", min: 0, width: 148 }),
  ],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M3 2h12M3 16h12M4.5 2v2.5L9 9l4.5-4.5V2M4.5 16v-2.5L9 9l4.5 4.5V16M7 14h4"/>
  </svg>`,
});
