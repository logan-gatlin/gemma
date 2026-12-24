import { input, instruments, number, ui, union } from "@gemma/core";
import { place, positionOf } from "./elements.js";
import { bent, draw } from "./follow.js";
import { level, smallest, terrain } from "./terrain.js";
import { perlin } from "./perlin.js";

export default {
  name: "Noise", accent: "#7bbcff",
  description: "A smooth random value from 0 to 1 for every place",
  tags: ["random", "perlin", "simplex", "wander", "drift", "wobble", "organic", "fractal", "turbulence", "variation", "seed", "natural", "wiggle"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 10.5C3 6 4 5 5.2 7.5S7 14 8.6 12 10.4 3 12 3.5 13.6 9 14.4 9.5 15.8 8.5 16.5 7"/>
  </svg>`,
  inputs: {
    place: input(union(number(), place), 0),
    size: input(number(), 1),
    detail: input(number(), 0),
    seed: input(number(), 0),
  },
  validate: { place: number() },
  outputs: { value: number() },
  execute({ inputs }) {
    const { place, ...look } = inputs;
    return Object.values(inputs).includes(null) ? null : { value: level(positionOf(place), look) };
  },
  actions: { slide: terrain.slide },
  display(context) {
    const [place, size, detail, seed] = ["place", "size", "detail", "seed"].map(key => instruments.sample(context, key));
    return [
      terrain(context, { place: positionOf(place), size, detail, seed }),
      ui.number("size", { min: smallest }),
      bent("detail", { min: 0, max: 1, format: "percentage" }, (p, plot) =>
        draw(p, plot, t => perlin([4 + 3 * t], Math.max(0, Math.min(1, plot.value)), 1))),
      ui.number("seed", { format: "integer" }),
    ];
  },
};
