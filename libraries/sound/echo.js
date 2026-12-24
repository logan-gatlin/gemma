import { createSound, input, instruments, number, sound, ui } from "@gemma/core";
import { seconds, viewOf } from "./timeline.js";

const width = 288, height = 112, rim = 14, top = 14, foot = height - 24, span = width - 2 * rim, tall = foot - top;
const shortest = 0.001, longest = 60, most = 0.98;
const within = (n, from, to) => Math.max(from, Math.min(to, n));

function scope(time, feedback, free, sounding) {
  const { mint, amber, low, glass } = instruments, color = sounding ? mint : low;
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
    const x = rim + step, y = foot - Math.max(2, tall * feedback), hand = free ? amber : low;
    p.line(x, foot - 2, x, y, hand, Math.max(1.4, Math.min(5, 0.6 * step)));
    p.draw.circle(x, y, 6, { fill: glass });
    p.draw.circle(x, y, 4.4, { fill: hand });
  });
}

export default {
  name: "Echo", accent: "#f0a35e",
  description: "A sound and its repeats, each quieter than the one before",
  tags: ["audio", "delay", "repeat", "feedback", "slapback", "dub", "tape", "bounce", "space", "effect"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round">
    <path d="M2.5 15V3M7 15V6.5M11.5 15V9.8M16 15v-2.4"/>
  </svg>`,
  inputs: { sound: sound(), time: input(number(), 0.3), feedback: input(number(), 0.5) },
  outputs: { sound: sound() },
  execute({ inputs: { sound, time, feedback }, connected }) {
    if (!connected.includes("sound") || time === null || feedback === null) return null;
    return { sound: createSound("echo", {
      from: createSound("mix", { from: sound }), time: within(time, shortest, longest), feedback: within(feedback, 0, most),
    }) };
  },
  actions: {
    move({ start, connected, dx, dy, shift }) {
      const fine = shift ? 0.1 : 1, view = viewOf(start.time, 2);
      return {
        ...dx && !connected.includes("time") && { time: Number(within(start.time + dx * width / span * view * fine, 0.01, view).toFixed(3)) },
        ...dy && !connected.includes("feedback") && { feedback: Number(within(start.feedback - dy * height / tall * fine, 0, most).toFixed(2)) },
      };
    },
  },
  display(context) {
    const { ports } = context, [time, feedback] = ["time", "feedback"].map(key => instruments.sample(context, key));
    const free = !(ports.time.connected && ports.feedback.connected);
    const face = scope(time === null ? null : within(time, shortest, longest), feedback === null ? null : within(feedback, 0, most), free, ports.sound.value !== null);
    if (free) face.cursor("grab").onDrag(ui.action("move"));
    return [
      instruments.mount(ui.fixed(width, height, face), { sound: height / 2 }, { sound: height / 2 }),
      ui.number("time", { format: "duration", min: shortest, max: longest }),
      ui.number("feedback", { format: "percentage", min: 0, max: most }),
    ];
  },
};
