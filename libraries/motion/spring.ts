import { clamp, input, instruments, node, number } from "@gemma/core";
import { bent, chase, draw, follow, followed, followedOf, stretch, type State, type Step } from "./follow.ts";

function dampingOf(bounce: number) {
  const loss = -Math.log(clamp(bounce));
  return loss === Infinity ? 1 : loss / Math.hypot(Math.PI, loss);
}

function swing({ gap, speed }: Step, bounce: number, turns: number) {
  const damping = dampingOf(bounce), ring = Math.sqrt(1 - damping * damping);
  const phase = 2 * Math.PI * Math.max(0, turns), angle = ring * phase, fade = Math.exp(-damping * phase);
  const along = Math.cos(angle), across = ring ? Math.sin(angle) / ring : phase;
  return {
    gap: fade * (gap * along + (speed + damping * gap) * across),
    speed: fade * (speed * along - (damping * speed + gap) * across),
  };
}

export default node({
  name: "Spring", accent: "#7bbcff",
  description: "Follow a value with a bounce",
  tags: ["bouncy", "elastic", "overshoot", "wobble", "jiggle", "ring", "damped", "physics", "bounce", "follow", "ease"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M9 1.5V3l5 1.8-10 3 10 3-10 3L9 15v1.5"/>
  </svg>`,
  types: {} as { state: State },
  remembers: true,
  everyTick: true,
  inputs: {
    value: input(followed, null, "The value to follow."),
    duration: input(number(), 0.5, "How long it takes to get there, in seconds."),
    bounce: input(number(), 0.3, "How far it swings past the value, from 0 to 1."),
  },
  outputs: followedOf,
  execute: context => follow(context, (state, shift) => {
    const { inputs: { duration, bounce }, delta } = context;
    if (duration === null || bounce === null || duration <= 0) return null;
    const next = swing(state, bounce, delta / duration);
    return { gap: next.gap + shift, speed: next.speed };
  }),
  display(context) {
    return [
      chase(context),
      bent("duration", { min: 0, format: "duration" }, (p, plot) => {
        const reach = stretch(plot.value);
        draw(p, plot, t => 1 - swing({ gap: 1, speed: 0 }, 0, t / reach).gap);
        p.draw.circle(plot.x + plot.w * reach, plot.y, 3.6, { fill: plot.color });
      }),
      bent("bounce", { min: 0, max: 1, format: "percentage" }, (p, plot) => {
        const { x, y, w, h, value, color } = plot, turns = 2.5, middle = y + h / 2;
        p.line(x, middle, x + w, middle, instruments.dim);
        draw(p, plot, t => 0.5 - 0.5 * swing({ gap: 1, speed: 0 }, value, turns * t).gap);
        const peak = Math.min(1, 0.5 / Math.sqrt(1 - dampingOf(value) ** 2));
        p.draw.circle(x + w * peak / turns, middle - h / 2 * clamp(value), 3.6, { fill: color });
      }),
    ];
  },
});
