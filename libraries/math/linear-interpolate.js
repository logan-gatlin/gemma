import { any, createSound, input, instruments, members, number, sound, union } from "@gemma/core";
import { rangePanel } from "./range-panel.js";

const either = union(number(), sound()), heard = value => value?.sound !== undefined, ends = { toLow: "At 0", toHigh: "At 1" };

function remap({ progress, toLow, toHigh }) {
  if (progress == null || toLow == null || toHigh == null) return {};
  if (heard(toLow) || heard(toHigh)) {
    const parts = [[toLow, 1 - progress, ends.toLow], [toHigh, progress, ends.toHigh]], odd = parts.find(([end]) => !heard(end) && end !== 0);
    if (odd) return { fault: `${odd[2]} must be a sound` };
    const sounds = parts.filter(([end]) => heard(end));
    return { from: sounds.map(([end]) => end), levels: sounds.map(([, level]) => level) };
  }
  if (progress === 0) return { result: toLow };
  if (progress === 1) return { result: toHigh };
  const result = toLow + (toHigh - toLow) * progress;
  return Number.isFinite(result) ? { result } : { fault: "Too large" };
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
    progress: [number(), "Where to go between the two ends, from 0 to 1."],
    toLow: input(either, 0, "What comes out when Progress is 0."),
    toHigh: input(either, 1, "What comes out when Progress is 1."),
  },
  outputs({ shapes, connected }) {
    const kinds = Object.keys(ends).filter(key => connected.includes(key)).map(key => members(shapes[key])), may = kind => kinds.flat().includes(kind);
    const result = kinds.some(kind => kind.every(shape => shape === sound())) ? sound() : may(any()) ? any() : may(sound()) ? either : number();
    return { result: [result, "The value between the two ends."] };
  },
  labels: { inputs: ends },
  execute({ inputs }) {
    const { result = null, from, levels } = remap(inputs);
    return { result: from ? createSound("mix", { from, levels }) : result };
  },
  display(context) {
    const [progress, low, high] = ["progress", "toLow", "toHigh"].map(key => instruments.sample(context, key));
    const result = context.output("result"), { fault } = remap({ progress, toLow: low, toHigh: high }), part = result === null ? null : progress;
    return [rangePanel(context, { given: "progress", first: "toLow", last: "toHigh" }, { value: progress, result, part, fault })];
  },
};
