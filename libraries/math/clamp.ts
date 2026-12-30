import { all } from "@gemma/core";
import { fraction } from "@gemma/core/internal.ts";
import { rangePanel } from "./range-panel.ts";

type Row = {
  /** The number to limit. */
  value: number | null;
  /** The lowest number that comes out. */
  min: number | null;
  /** The highest number that comes out. */
  max: number | null;
};

type Result = {
  /** The number, kept between the limits. */
  result: number | null;
};

export default class Clamp {
  static meta = {
    name: "Clamp", accent: "#6cc9a7",
    description: "Keep a number between two limits",
    tags: ["limit", "range", "bound", "clip", "min", "max", "saturate", "cap", "at most", "at least"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2 4v10m14-10v10M2 9h14M6 6l-3 3 3 3m6-6 3 3-3 3"/>
    </svg>`,
  };
  min = 0;
  max = 1;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ value, min, max }) => {
      if (value === null || min === null || max === null) return { result: null };
      return { result: Math.max(Math.min(min, max), Math.min(value, Math.max(min, max))) };
    });
  }

  display({ value, min, max }: Row) {
    const { outputs, index } = all<Clamp>(), result = outputs[index]?.result;
    const share = (n?: number | null) => {
      if (n == null || result == null || min === null || max === null) return null;
      return min === max ? 0.5 : fraction(n, min, max);
    };
    return rangePanel(["value", value], ["min", min], ["max", max], ["result", result], share(result), share(value));
  }
}
