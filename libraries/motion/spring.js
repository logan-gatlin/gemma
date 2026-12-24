import { input, instruments, number } from "@gemma/core";
import { bent, chase, draw, duration, follow, followed, stretch } from "./follow.js";

function dampingOf(bounce) {
  const loss = -Math.log(Math.max(0, Math.min(1, bounce)));
  return loss === Infinity ? 1 : loss / Math.hypot(Math.PI, loss);
}

function swing({ gap, speed }, bounce, turns) {
  const damping = dampingOf(bounce), ring = Math.sqrt(1 - damping * damping);
  const phase = 2 * Math.PI * Math.max(0, turns), angle = ring * phase, fade = Math.exp(-damping * phase);
  const along = Math.cos(angle), across = ring ? Math.sin(angle) / ring : phase;
  return {
    gap: fade * (gap * along + (speed + damping * gap) * across),
    speed: fade * (speed * along - (damping * speed + gap) * across),
  };
}

export default {
  name: "Spring", accent: "#7bbcff",
  description: "Follow a value with a bounce",
  tags: ["bounce", "bouncy", "elastic", "overshoot", "wobble", "jiggle", "ring", "damped", "physics", "follow", "ease"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 1.5V3l5 1.8-10 3 10 3-10 3L9 15v1.5"/>
  </svg>`,
  stateful: true,
  inputs: { value: followed, time: input(number(), 500), bounce: input(number(), 0.3) },
  validate: { time: duration, bounce: n => n >= 0 && n <= 1 },
  outputs: { value: number() },
  labels: { outputs: { value: "Result" } },
  execute: context => follow(context, (state, shift) => {
    const { inputs: { time, bounce }, delta } = context, next = swing(state, bounce, delta * 1000 / time);
    return time > 0 ? { gap: next.gap + shift, speed: next.speed } : null;
  }),
  display(context) {
    return [
      chase(context),
      bent(context, "time", { min: 0, format: "duration" }, (p, plot) => {
        const reach = stretch(plot.value);
        draw(p, plot, t => 1 - swing({ gap: 1, speed: 0 }, 0, t / reach).gap);
        p.draw.circle(plot.x + plot.w * reach, plot.y, 3.6, { fill: plot.color });
      }),
      bent(context, "bounce", { min: 0, max: 1, format: "percentage" }, (p, plot) => {
        const { x, y, w, h, value, color } = plot, turns = 2.5, middle = y + h / 2;
        p.line(x, middle, x + w, middle, instruments.dim);
        draw(p, plot, t => 0.5 - 0.5 * swing({ gap: 1, speed: 0 }, value, turns * t).gap);
        const peak = Math.min(1, 0.5 / Math.sqrt(1 - dampingOf(value) ** 2));
        p.draw.circle(x + w * peak / turns, middle - h / 2 * Math.max(0, Math.min(1, value)), 3.6, { fill: color });
      }),
    ];
  },
};
