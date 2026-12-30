import { all, type Range, type Step, type Percent } from "@gemma/core";
import { canvas, field, plate } from "@gemma/ui";
import { filled, number, plugged } from "@gemma/core/internal.ts";
import { positionOf, type Location } from "./elements.ts";
import { level, smallest, startOf, terrain } from "./terrain.ts";
import { perlin } from "./perlin.ts";

type Row = {
  /** Where in the pattern to read; move it for a value that wanders. */
  place: number | Location | null;
  /** How far apart the hills of the pattern lie. */
  size?: Range<0.001> | null;
  /** How much fine roughness is added. */
  detail: Percent | null;
  /** Each number gives a different random pattern. */
  seed: Step<1> | null;
};

type Result = {
  /** The random value at that place, from 0 to 1. */
  value: number | null;
};

export default class Noise {
  static meta = {
    name: "Noise", accent: "#7bbcff",
    description: "A smooth random value from 0 to 1 for every place",
    tags: ["random", "perlin", "simplex", "wander", "drift", "wobble", "organic", "fractal", "turbulence", "variation", "seed", "natural", "wiggle", "shake", "jitter", "flicker", "chance", "dice"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 10.5C3 6 4 5 5.2 7.5S7 14 8.6 12 10.4 3 12 3.5 13.6 9 14.4 9.5 15.8 8.5 16.5 7"/>
    </svg>`,
  };
  place: number | Location = 0;
  size?: Range<0.001>;
  detail: Percent = 0;
  seed: Step<1> = 0;

  execute(given: readonly Row[]): Result[] {
    return given.map((row) => {
      const { place, detail, seed } = row, at = positionOf(place);
      const look = { size: row.size === undefined ? startOf(place) : row.size, detail, seed };
      return { value: at && filled(look) ? level(at, look) : null };
    });
  }

  display({ place, size, detail, seed }: Row) {
    const { outputs, index } = all<Noise>(), value = outputs[index]?.value ?? null;
    const start = startOf(place), rough = canvas(212, 40, p => {
      const wired = plugged("detail");
      p.rect(0, 0, 212, 40, wired ? "glass" : "paper");
      if (detail !== null) p.path(Array.from({ length: 51 }, (_, i) => [10 + i * 2.1, 32 - 24 * perlin([4 + 3 * i / 50], detail, 1)] as const),
        { stroke: wired ? "cable" : "bright", width: 2 });
      p.show(detail, 119, 0, 93, 40, { type: "detail", fill: "#00000000" });
    }).ports({ input: "detail" });
    return plate(
      terrain(place, value, start, { size: size === undefined ? start : size, detail, seed }),
      size === undefined ? canvas(212, 28, p => p.show(start, 0, 0, 212, 28, {
        id: "size", type: number({ min: smallest }), onPress: ({ value }) => ({ size: value }),
      })).ports({ input: "size" }) : field("size"),
      rough, field("seed"),
    );
  }
}
