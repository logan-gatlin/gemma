import { input, instruments, number } from "@gemma/core";
import * as legacy from "./legacy-remap.js";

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
  config: { toLow: 0, toHigh: 1, ...legacy.settings },
  inputs: ({ config }) => ({
    value: number(), toLow: input(number(), config.toLow), toHigh: input(number(), config.toHigh),
    ...(legacy.applies(config) ? legacy.inputs(config) : {}),
  }),
  outputs: { value: number() },
  execute({ inputs, config }) {
    if (legacy.applies(config)) return { value: legacy.remap(inputs).value };
    const result = remap(inputs);
    return { value: Number.isFinite(result) ? result : null };
  },
  display(context) {
    if (legacy.applies(context.config)) return legacy.display(context);
    const value = instruments.sample(context, "value"), result = context.output("value");
    const missing = [value, instruments.sample(context, "toLow"), instruments.sample(context, "toHigh")]
      .some(n => n == null);
    return [instruments.slideRule(context, {
      value, result, part: result == null ? null : value, fault: result == null && !missing ? "Too large" : null,
    })];
  },
};
