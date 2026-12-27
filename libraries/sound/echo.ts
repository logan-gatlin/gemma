import { createSound, input, node, number, output, sound, typeOf } from "@gemma/core";
import { canvas, field, moved, plate, steady, type Look } from "@gemma/ui";
import { seconds, viewOf } from "./timeline.ts";

const width = 288, height = 112, rim = 14, top = 14, foot = height - 24, span = width - 2 * rim, tall = foot - top;
const shortest = 0.001, longest = 60, most = 0.98;

function scope(time: number | null, feedback: number | null, sounding: boolean) {
  const color = sounding ? "cable" : "quiet", view = steady(viewOf(time ?? 0, 2));
  const grip = { cursor: "grab", onDrag: {
    delay: ({ dx }) => time === null ? undefined : moved(time, dx, view / span, { min: shortest, max: Math.min(longest, view) }),
    feedback: ({ dy }) => feedback === null ? undefined : moved(feedback, -dy, 1 / tall, { min: 0, max: most }),
  } } satisfies Look;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, { fill: "glass", ...grip });
    seconds(p, rim, foot, span, view);
    p.path([[rim, foot - 2], [rim, top]], { stroke: color, width: 5 });
    if (time === null || feedback === null) return;
    const step = span * time / view, weight = Math.max(1, Math.min(5, 0.6 * step));
    let bars = "";
    for (let k = 2; k * step <= span + 0.5 && k < 300; k++) {
      const level = tall * feedback ** k;
      if (level < 1) break;
      bars += `M${(rim + k * step).toFixed(1)} ${foot - 1}V${(foot - level).toFixed(1)}`;
    }
    if (bars) p.path(bars, { stroke: color, width: weight });
    const x = rim + step, y = foot - Math.max(2, tall * feedback);
    p.path([[x, foot - 2], [x, y]], { stroke: typeOf("delay") && typeOf("feedback") ? "cable" : "hand", width: weight });
    p.circle(x, y, 7, { fill: "handle", color: "hand", ...grip });
  }).ports({ input: "sound", output: "sound" });
}

export default node({
  name: "Echo", accent: "#f0a35e",
  description: "A sound and its repeats, each quieter than the one before",
  tags: ["audio", "delay", "repeat", "feedback", "slapback", "dub", "tape", "effect", "bounce", "space"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
    <path d="M2.5 15V3M7 15V6.5M11.5 15V9.8M16 15v-2.4"/>
  </svg>`,
  inputs: {
    sound: input(sound(), null, "The sound to repeat."),
    delay: input(number({ min: shortest, max: longest, unit: "s" }), 0.3, "How long until the next repeat, in seconds."),
    feedback: input(number({ min: 0, max: most, unit: "%" }), 0.5, "How loud each repeat is next to the one before, from 0 to 1."),
  },
  outputs: { sound: output(sound(), "The sound with its repeats.") },
  execute({ sound, delay, feedback }) {
    if (!typeOf("sound") || delay === null || feedback === null) return null;
    return { sound: createSound("echo", { from: createSound("mix", { from: sound }), time: delay, feedback }) };
  },
  display: ({ sound, delay, feedback }) => plate(scope(delay, feedback, sound !== null), field("delay"), field("feedback")),
});
