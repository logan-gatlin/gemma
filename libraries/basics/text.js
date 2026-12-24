import { instruments, ui } from "@gemma/core";
import { source } from "./source.js";

export default source({
  name: "Text",
  output: "text",
  value: "",
  display: () => [
    ui.column([instruments.clip(), instruments.source("text", ui.textEditor("text", { page: { sheet: true } }))], { gap: "joined" }),
  ],

  description: "A text that you write",
  tags: ["string", "message"],
  icon: `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18" fill="currentColor">
    <path d="M4 2h10v1.6H10V15H8V3.6H4Z"/>
  </svg>`,
});
