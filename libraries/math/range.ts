import { input, number, output } from "@gemma/core";
import { node } from "@gemma/core/internal.ts";
import { rangePanel } from "./range-panel.ts";

export default node({
  whole: "each",
  name: "Range", accent: "#6cc9a7",
  description: "Tell where a number lies between two ends, as 0 to 1",
  tags: ["normalize", "map", "rescale", "fit", "remap", "inverse lerp", "scale", "linear", "position", "percent", "progress", "convert", "reverse"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 3.5h13M5.5 14.5h7M2.5 3.5l3 11M15.5 3.5l-3 11"/>
  </svg>`,
  inputs: {
    value: input(number(), null, "Wire the value from Number because this input ignores project settings."),
    low: input(number(), 0, "The number that gives 0."),
    high: input(number(), 100, "The number that gives 1."),
  },
  outputs: { progress: output(number(), "How far the number has come from Low to High, as 0 to 1.") },
  execute({ value, low, high }) {
    if (value === null || low === null || high === null) return null;
    const progress = low === high ? 0 : (value / 2 - low / 2) / (high / 2 - low / 2);
    if (!Number.isFinite(progress)) throw "The result is too large";
    return { progress };
  },
  display: ({ value, low, high }, { progress, error }) => rangePanel(["value", value], ["low", low], ["high", high], ["progress", progress, error], progress),
});
