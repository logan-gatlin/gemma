import { input, instruments, node, number, output, ui, union, optional } from "@gemma/core";
import { filled } from "@gemma/core/internal.ts";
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
    size: input(optional(number({ min: smallest })), null, "How far apart the hills of the pattern lie."),
    detail: input(number({ min: 0, max: 1, unit: "%" }), 0, "How much fine roughness is added."),
    seed: input(number({ step: 1 }), 0, "Each number gives a different random pattern."),
  },
  outputs: { value: output(number(), "The random value at that place, from 0 to 1.") },
  execute({ inputs }) {
    const { place, detail, seed } = inputs, at = positionOf(place);
    const look = { size: inputs.size === undefined ? startOf(place) : inputs.size, detail, seed };
    return at && filled(look) ? { value: level(at, look) } : null;
  },
  actions: { slide: terrain.slide },
  display(context) {
    const { place, size, detail, seed } = instruments.samples(context, ["place", "size", "detail", "seed"]), start = startOf(place);
    return [
      terrain(context, { place: positionOf(place), start, size: size ?? start, detail, seed }),
      ui.number("size", { from: context.ports.size.connected ? undefined : size ?? start }),
      bent("detail", (p, plot) =>
        draw(p, plot, t => perlin([4 + 3 * t], plot.value, 1))),
      ui.number("seed"),
    ];
  },
});
