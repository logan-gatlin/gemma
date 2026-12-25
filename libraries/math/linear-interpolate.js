import { input, number, output } from "@gemma/core";
import { rangePanel } from "./range-panel.js";
import { either, isSound, kindOf, mix } from "./sounds.js";

const ends = { toLow: "At 0", toHigh: "At 1" };

function remap({ progress, toLow, toHigh }) {
  if (progress === null || toLow === null || toHigh === null) return null;
  if (isSound(toLow) || isSound(toHigh)) return mix([ends.toLow, toLow, 1 - progress], [ends.toHigh, toHigh, progress]);
  if (progress === 0) return toLow;
  if (progress === 1) return toHigh;
  const result = toLow + (toHigh - toLow) * progress;
  if (!Number.isFinite(result)) throw "The result is too large";
  return result;
}

export default {
  name: "Linear Interpolate", accent: "#6cc9a7",
  description: "Map 0 and 1 to the two ends of a range, or fade from one sound to another",
  tags: ["range", "map", "scale", "rescale", "fit", "linear", "convert", "reverse", "remap", "lerp",
    "interpolate", "linear interpolation", "offset", "sound", "crossfade", "fade", "blend", "mix", "dry", "wet"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
  </svg>`,
  inputs: {
    progress: input(number(), null, "Where to go between the two ends, from 0 to 1."),
    toLow: input(either, 0, "What comes out when Progress is 0."),
    toHigh: input(either, 1, "What comes out when Progress is 1."),
  },
  outputs: facts => ({ result: output(kindOf(facts, Object.keys(ends)), "The value between the two ends.") }),
  labels: { inputs: ends },
  execute: ({ inputs }) => ({ result: remap(inputs) }),
  display(context) {
    const progress = context.ports.progress.value, result = context.output("result");
    return [rangePanel(context, { given: "progress", first: "toLow", last: "toHigh" }, { value: progress, result, part: result === null ? null : progress })];
  },
};
