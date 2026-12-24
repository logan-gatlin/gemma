import { any, createSound, input, instruments, members, number, sound, union } from "@gemma/core";
import { rangePanel } from "./range-panel.js";

const either = union(number(), sound()), heard = value => value?.sound !== undefined, ends = { toLow: "At 0", toHigh: "At 1" };

function remap({ value, toLow, toHigh }) {
  if (value == null || toLow == null || toHigh == null) return {};
  if (heard(toLow) || heard(toHigh)) {
    const parts = [[toLow, 1 - value, ends.toLow], [toHigh, value, ends.toHigh]], odd = parts.find(([end]) => !heard(end) && end !== 0);
    if (odd) return { fault: `${odd[2]} must be a sound` };
    const sounds = parts.filter(([end]) => heard(end));
    return { from: sounds.map(([end]) => end), levels: sounds.map(([, level]) => level) };
  }
  if (value === 0) return { value: toLow };
  if (value === 1) return { value: toHigh };
  const result = toLow + (toHigh - toLow) * value;
  return Number.isFinite(result) ? { value: result } : { fault: "Too large" };
}

export default {
  name: "Linear Interpolate", accent: "#6cc9a7",
  description: "Map 0 and 1 to the two ends of a range, or fade from one sound to another",
  tags: ["range", "map", "scale", "rescale", "fit", "linear", "convert", "reverse", "remap", "lerp",
    "interpolate", "linear interpolation", "offset", "sound", "crossfade", "fade", "blend", "mix", "dry", "wet"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
  </svg>`,
  inputs: { value: number(), toLow: input(either, 0), toHigh: input(either, 1) },
  outputs({ shapes, connected }) {
    const kinds = Object.keys(ends).filter(key => connected.includes(key)).map(key => members(shapes[key]));
    if (kinds.some(kind => kind.every(shape => shape === sound()))) return { value: sound() };
    return { value: kinds.flat().includes(any()) ? any() : kinds.flat().includes(sound()) ? either : number() };
  },
  labels: { inputs: { value: "Position", ...ends }, outputs: { value: "Result" } },
  execute({ inputs }) {
    const { value = null, from, levels } = remap(inputs);
    return { value: from ? createSound("mix", { from, levels }) : value };
  },
  display(context) {
    const [value, low, high] = ["value", "toLow", "toHigh"].map(key => instruments.sample(context, key));
    const result = context.output("value"), { fault } = remap({ value, toLow: low, toHigh: high }), part = result === null ? null : value;
    return [rangePanel(context, { first: "toLow", last: "toHigh" }, { value, result, part, fault })];
  },
};
