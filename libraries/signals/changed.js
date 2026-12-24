import { one } from "@gemma/core";
import { detector } from "./detector.js";

export default detector("Changed", one(), ({ changed }) => changed("value"), "Pulse when a value changes",
  `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1 13h4V5h4v8h4V5h4"/>
  </svg>`);
