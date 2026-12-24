import { boolean } from "@gemma/core";
import { detector } from "./detector.js";

export default detector("Falling Edge", boolean(), (a, b) => a === true && b === false,
  "Pulse once on a transition from true to false",
  `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1 4h7v10h8M5 11l3 3 3-3"/>
  </svg>`, "fall");
