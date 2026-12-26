import { node, number, output, setting } from "@gemma/core";
import { field, knob, plate, row } from "@gemma/ui";

export default node({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M7 2 5 16M13 2l-2 14M3 6h13M2 12h13"/>
  </svg>`,
  name: "Number",
  settings: { value: setting(number(), 0) },
  outputs: { value: output(number(), "The number on the node.") },
  execute: ({ value }) => ({ value }),
  display: () => plate(row(knob("value"), field("value", { label: "" }).width(123).height(43).fontSize(22))),
  description: "A number that you set", tags: ["scalar", "constant", "value", "type", "parameter", "fixed", "knob", "slider", "input"],
});
