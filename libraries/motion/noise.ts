import { clamp, filled, input, instruments, literal, node, number, output, ui, union } from "@gemma/core";
import { place, positionOf } from "./elements.ts";
import { bent, draw } from "./follow.ts";
import { level, smallest, startOf, terrain } from "./terrain.ts";
import { perlin } from "./perlin.ts";

export default node({
  name: "Noise", accent: "#7bbcff",
  description: "A smooth random value from 0 to 1 for every place",
  tags: ["random", "perlin", "simplex", "wander", "drift", "wobble", "organic", "fractal", "turbulence", "variation", "seed", "natural", "wiggle", "shake", "jitter", "flicker", "chance", "dice"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 10.5C3 6 4 5 5.2 7.5S7 14 8.6 12 10.4 3 12 3.5 13.6 9 14.4 9.5 15.8 8.5 16.5 7"/>
  </svg>`,
  inputs: {
    place: input(union(number(), place), 0, "Where in the pattern to read; move it for a value that wanders."),
    size: input(union(number(), literal(null)), null, "How far apart the hills of the pattern lie.", { role: "override" }),
    detail: input(number(), 0, "How much fine roughness is added."),
    seed: input(number(), 0, "Each number gives a different random pattern."),
  },
  validate: { place: number() },
  outputs: { value: output(number(), "The random value at that place, from 0 to 1.") },
  execute({ inputs, connected }) {
    const { place, detail, seed } = inputs, at = positionOf(place);
    const look = { size: connected.includes("size") ? inputs.size : inputs.size ?? startOf(place), detail, seed };
    return at && filled(look) ? { value: level(at, look) } : null;
  },
  actions: { slide: terrain.slide },
  display(context) {
    const { place, size, detail, seed } = instruments.samples(context, ["place", "size", "detail", "seed"]), start = startOf(place);
    return [
      terrain(context, { place: positionOf(place), start, size: size ?? start, detail, seed }),
      ui.number("size", { min: smallest, from: context.ports.size.connected ? undefined : size ?? start }),
      bent("detail", { min: 0, max: 1, format: "percentage" }, (p, plot) =>
        draw(p, plot, t => perlin([4 + 3 * t], clamp(plot.value), 1))),
      ui.number("seed", { format: "integer" }),
    ];
  },
});
