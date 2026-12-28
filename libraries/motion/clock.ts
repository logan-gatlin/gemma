import { node, number, output } from "@gemma/core";
import { elapsed } from "@gemma/core/internal.ts";
import { plate } from "@gemma/ui";
import { clockFace } from "./clock-face.ts";

export default node({
  name: "Clock",
  outputs: { elapsed: output(number(), "The seconds since the project started.") },
  execute: () => ({ elapsed: elapsed() }),
  display: (_, { elapsed = null }) => plate(clockFace(elapsed)),

  description: "Read the simulation time in seconds",
  tags: ["time", "seconds", "elapsed seconds", "timeline"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <circle cx="9" cy="9" r="7"/><path d="M9 4.8V9l3 1.8"/>
  </svg>`,
  accent: "#7bbcff",
});
