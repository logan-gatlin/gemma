import { input, node, number } from "@gemma/core";
import { bent, chase, draw, follow, followed, followedOf, stretch, type State } from "./follow.ts";

const settle = Math.log(100);
const left = (elapsed: number, time: number) => time > 0 ? Math.exp(-settle * elapsed / time) : 0;

export default node({
  name: "Smooth", accent: "#7bbcff",
  description: "Follow a value gently",
  tags: ["lag", "filter", "ease", "slew", "envelope", "follower", "low pass", "attack", "release", "glide", "damp", "soften", "average", "noisy", "jitter", "calm", "sensor"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 14.5h3C6 6.5 9 4 16.5 3.5"/><path d="M4.5 10V3.5H8" stroke-width="1.2" opacity=".6"/>
  </svg>`,
  types: {} as { state: State },
  remembers: true,
  everyTick: true,
  inputs: {
    value: input(followed, null, "The value to follow."),
    rise: input(number({ min: 0, unit: "s" }), 0.3, "How long it takes to climb to a higher value, in seconds."),
    fall: input(number({ min: 0, unit: "s" }), 0.3, "How long it takes to drop to a lower value, in seconds."),
  },
  outputs: followedOf,
  execute: context => follow(context, ({ gap }, shift) => {
    const { inputs: { rise, fall }, delta } = context, time = (gap: number) => (gap < 0 ? rise : fall) ?? 0;
    const rest = gap * left(delta, time(gap)) + shift;
    return { gap: time(rest) > 0 ? rest : 0 };
  }),
  display: context => [chase(context), ...["rise", "fall"].map(key => bent(key, (p, plot) => {
    const reach = stretch(plot.value), up = key === "rise";
    draw(p, plot, t => {
      const s = left(t, reach);
      return up ? 1 - s : s;
    });
    const x = plot.x + plot.w * reach, y = up ? plot.y : plot.y + plot.h;
    p.draw.circle(x, y, 3.6, { fill: plot.color });
  }))],
});
