import { input, instruments, node, number, output } from "@gemma/core";
import { rangePanel } from "./range-panel.ts";

export default node({
  name: "Clamp", accent: "#6cc9a7",
  description: "Keep a number between two limits",
  tags: ["limit", "range", "bound", "clip", "min", "max", "saturate", "cap", "at most", "at least"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 4v10m14-10v10M2 9h14M6 6l-3 3 3 3m6-6 3 3-3 3"/>
  </svg>`,
  inputs: {
    value: input(number(), null, "The number to limit."),
    min: input(number(), 0, "The lowest number that comes out."),
    max: input(number(), 1, "The highest number that comes out."),
  },
  outputs: { result: output(number(), "The number, kept between the limits.") },
  execute({ inputs: { value, min, max } }) {
    if (value === null || min === null || max === null) return null;
    return { result: Math.max(Math.min(min, max), Math.min(value, Math.max(min, max))) };
  },
  display(context) {
    const { value, min, max } = instruments.samples(context, ["value", "min", "max"]), result = context.outputs.result;
    const share = (n: number | null) => {
      if (n === null || result === null || min === null || max === null) return null;
      const k = Number.isFinite(max - min) ? 1 : 0.5;
      return min === max ? 0.5 : (n * k - min * k) / (max * k - min * k);
    };
    return [rangePanel(context, { first: "min", last: "max", stops: true }, { value, result, part: share(result), given: share(value) })];
  },
});
