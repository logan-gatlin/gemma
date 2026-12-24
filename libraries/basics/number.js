import { instruments } from "@gemma/core";
import { source } from "./source.js";

export default source({
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M7 2 5 16M13 2l-2 14M3 6h13M2 12h13"/>
  </svg>`,
  housing: "meter",
  name: "Number", value: 0,
  display: context => [instruments.encoder(context, "value")],
  description: "A number that you set", tags: ["scalar", "constant", "value"],
});
