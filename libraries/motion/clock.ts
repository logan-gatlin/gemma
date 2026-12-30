import { all } from "@gemma/core";
import { elapsed } from "@gemma/core/internal.ts";
import { plate } from "@gemma/ui";
import { clockFace } from "./clock-face.ts";

type Result = {
  /** The seconds since the project started. */
  elapsed: number | null;
};

export default class Clock {
  static meta = {
    name: "Clock",
    description: "Read the simulation time in seconds",
    tags: ["time", "seconds", "elapsed seconds", "timeline"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <circle cx="9" cy="9" r="7"/><path d="M9 4.8V9l3 1.8"/>
    </svg>`,
    accent: "#7bbcff",
  };

  execute(): Result[] {
    return [{ elapsed: elapsed() }];
  }

  display() {
    const { outputs, index } = all<Clock>(), elapsed = outputs[index]?.elapsed ?? null;
    return plate(clockFace(elapsed));
  }
}
