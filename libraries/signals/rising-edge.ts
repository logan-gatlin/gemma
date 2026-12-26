import { boolean } from "@gemma/core";
import { detector } from "./detector.ts";

export default detector("Rising Edge", boolean(), (now, before) => now === true && before === false,
  "Pulse when a signal turns on",
  `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1 14h7V4h8M5 7l3-3 3 3"/>
  </svg>`, "rise");
