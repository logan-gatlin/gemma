import { input, instruments, number } from "@gemma/core";
import { rangePanel } from "./range-panel.js";

function remap({ value, toLow, toHigh }) {
  if (value == null || toLow == null || toHigh == null) return null;
  if (value === 0) return toLow;
  if (value === 1) return toHigh;
  return toLow + (toHigh - toLow) * value;
}

export default {
  name: "Linear Interpolate", accent: "#6cc9a7",
  description: "Map 0 and 1 to the two ends of a range",
  tags: ["range", "map", "scale", "rescale", "fit", "linear", "convert", "reverse", "remap", "lerp",
    "interpolate", "linear interpolation", "offset"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
  </svg>`,
  inputs: { value: number(), toLow: input(number(), 0), toHigh: input(number(), 1) },
  outputs: { value: number() },
  labels: { inputs: { value: "Position", toLow: "At 0", toHigh: "At 1" }, outputs: { value: "Result" } },
  execute({ inputs }) {
    const result = remap(inputs);
    return { value: Number.isFinite(result) ? result : null };
  },
  display(context) {
    const [value, low, high] = ["value", "toLow", "toHigh"].map(key => instruments.sample(context, key));
    const result = context.output("value"), missing = [value, low, high].some(n => n == null);
    const fault = result !== null || missing ? null : "Too large", part = result === null ? null : value;
    return [rangePanel(context, { first: "toLow", last: "toHigh", arrows: 1 }, { value, result, part, fault })];
  },
};
