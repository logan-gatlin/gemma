import { input, instruments, number } from "@gemma/core";
import { rangePanel } from "./range-panel.js";

export default {
  name: "Range", accent: "#6cc9a7",
  description: "Tell where a number lies between two ends, as 0 to 1",
  tags: ["normalize", "map", "scale", "rescale", "fit", "remap", "inverse lerp", "linear", "position", "percent", "progress", "convert", "reverse"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 3.5h13M5.5 14.5h7M2.5 3.5l3 11M15.5 3.5l-3 11"/>
  </svg>`,
  inputs: {
    value: [number(), "The number to place between the two ends."],
    low: input(number(), 0, "The number that gives 0."),
    high: input(number(), 100, "The number that gives 1."),
  },
  outputs: { progress: [number(), "How far the number has come from Low to High, as 0 to 1."] },
  execute({ inputs: { value, low, high } }) {
    if (value === null || low === null || high === null) return null;
    const progress = low === high ? 0 : (value / 2 - low / 2) / (high / 2 - low / 2);
    return { progress: Number.isFinite(progress) ? progress : null };
  },
  display(context) {
    const [value, low, high] = ["value", "low", "high"].map(key => instruments.sample(context, key));
    const result = context.output("progress"), missing = [value, low, high].some(n => n == null);
    const fault = result !== null || missing ? null : "Too large";
    return [rangePanel(context, { first: "low", last: "high", found: "progress" }, { value, result, part: result, fault })];
  },
};
