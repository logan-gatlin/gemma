import { input, node, number, output, type Values } from "@gemma/core";
import type { Channels } from "@gemma/core/blocks.ts";
import { keysOf } from "@gemma/core/internal.ts";
import { rangePanel } from "./range-panel.ts";
import { either, isSound, kindOf, mix } from "./sounds.ts";

const ends = { toLow: "At 0", toHigh: "At 1" };
const inputs = {
  progress: input(number(), null, "Where to go between the two ends, from 0 to 1."),
  toLow: input(either, 0, "What comes out when Progress is 0.", { label: ends.toLow }),
  toHigh: input(either, 1, "What comes out when Progress is 1.", { label: ends.toHigh }),
};

function remap({ progress, toLow, toHigh }: Values<typeof inputs>, previous?: Channels) {
  if (progress === null || toLow === null || toHigh === null) return { result: null };
  if (isSound(toLow) || isSound(toHigh)) return mix(previous, [[ends.toLow, toLow, 1 - progress, "toLow"], [ends.toHigh, toHigh, progress, "toHigh"]]);
  if (progress === 0) return { result: toLow };
  if (progress === 1) return { result: toHigh };
  const result = toLow + (toHigh - toLow) * progress;
  if (!Number.isFinite(result)) throw "The result is too large";
  return { result };
}

export default node({
  name: "Linear Interpolate", accent: "#6cc9a7",
  description: "Map 0 and 1 to the two ends of a range, or fade from one sound to another",
  tags: ["rescale", "range", "map", "fit", "linear", "convert", "scale", "fade", "reverse", "remap", "lerp", "interpolate", "linear interpolation",
    "between", "offset", "sound", "crossfade", "blend", "mix", "dry", "wet"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
  </svg>`,
  inputs,
  outputs: () => ({ result: output(kindOf(keysOf(ends), ["progress"]), "The value between the two ends.") }),
  execute: (given, { channels }) => remap(given, channels),
  display: ({ progress, toLow, toHigh }, { result, error }) =>
    rangePanel(["progress", progress], ["toLow", toLow], ["toHigh", toHigh], ["result", result, error], result == null ? null : progress),
});
