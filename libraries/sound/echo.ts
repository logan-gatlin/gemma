import { clamp, createSound, filled, input, instruments, node, number, output, sound, ui } from "@gemma/core";
import { seconds, viewOf } from "./timeline.ts";

const width = 288, height = 112, rim = 14, top = 14, foot = height - 24, span = width - 2 * rim, tall = foot - top;
const shortest = 0.001, longest = 60, most = 0.98;

function scope(time: number | null, feedback: number | null, free: boolean, sounding: boolean) {
  const { mint, amber, low } = instruments, color = sounding ? mint : low;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    const view = viewOf(time ?? 0, 2);
    seconds(p, rim, foot, span, view);
    p.line(rim, foot - 2, rim, top, color, 5);
    if (time === null || feedback === null) return;
    const step = span * time / view;
    let bars = "";
    for (let k = 2; k * step <= span + 0.5 && k < 300; k++) {
      const level = tall * feedback ** k;
      if (level < 1) break;
      bars += `M${(rim + k * step).toFixed(1)} ${foot - 1}V${(foot - level).toFixed(1)}`;
    }
    if (bars) p.draw.path(bars, { stroke: color, strokeWidth: Math.max(1, Math.min(5, 0.6 * step)) });
    const x = rim + step, y = foot - Math.max(2, tall * feedback), hand = free ? amber : mint;
    p.line(x, foot - 2, x, y, hand, Math.max(1.4, Math.min(5, 0.6 * step)));
    p.bead(x, y, 6, !free, amber);
  });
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
    delay: input(number(), 0.3, "How long until the next repeat, in seconds."),
    feedback: input(number(), 0.5, "How loud each repeat is next to the one before, from 0 to 1."),
  },
  outputs: { sound: output(sound(), "The sound with its repeats.") },
  execute({ inputs: { sound, delay, feedback }, connected }) {
    if (!connected.includes("sound") || delay === null || feedback === null) return null;
    return { sound: createSound("echo", {
      from: createSound("mix", { from: sound }), time: clamp(delay, shortest, longest), feedback: clamp(feedback, 0, most),
    }) };
  },
  actions: {
    move({ start, dx, dy, moved }) {
      if (!filled(start, "delay", "feedback")) return {};
      const view = viewOf(start.delay, 2);
      return { delay: moved(start.delay, dx, view / span, { min: shortest, max: view }), feedback: moved(start.feedback, -dy, 1 / tall, { min: 0, max: most }) };
    },
  },
  display(context) {
    const { ports } = context, { delay, feedback } = instruments.samples(context, ["delay", "feedback"]);
    const free = !(ports.delay.connected && ports.feedback.connected);
    const face = scope(delay === null ? null : clamp(delay, shortest, longest), feedback === null ? null : clamp(feedback, 0, most), free, ports.sound.value !== null);
    return [
      instruments.mount(ui.fixed(width, height, face.onDrag(free && ui.action("move"))), { sound: height / 2 }, { sound: height / 2 }),
      ui.number("delay", { format: "duration", min: shortest, max: longest }),
      ui.number("feedback", { format: "percentage", min: 0, max: most }),
    ];
  },
});
