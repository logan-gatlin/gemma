import { fraction, nodeError } from "@gemma/core/internal.ts";
import { scalePanel } from "./scale-panel.ts";

type Row = {
  /** Wire the value from Number because this input ignores project settings. */
  value: number;
  /** The number that gives 0. */
  low: number;
  /** The number that gives 1. */
  high: number;
};

type Result = {
  /** How far the number has come from Low to High, as 0 to 1. */
  progress: number;
};

export default class Normalize {
  static meta = {
    name: "Normalize", accent: "#6cc9a7",
    description: "Tell where a number lies between two ends, as 0 to 1",
    tags: ["range", "map", "rescale", "fit", "remap", "inverse lerp", "scale", "linear", "position", "percent", "progress", "convert", "reverse"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2.5 3.5h13M5.5 14.5h7M2.5 3.5l3 11M15.5 3.5l-3 11"/>
    </svg>`,
  };
  low = 0;
  high = 100;

  execute({ value, low, high }: Row): Result {
    const progress = fraction(value, low, high);
    if (!Number.isFinite(progress)) throw "The result is too large";
    return { progress };
  }

  display({ value, low, high }: Partial<Row>, output?: Result) {
    const progress = output?.progress;
    return scalePanel(["value", value], ["low", low], ["high", high], ["progress", progress, nodeError()], progress);
  }
}
