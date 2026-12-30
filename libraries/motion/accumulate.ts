import { delta, all, type Unit } from "@gemma/core";
import { roundoff } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { Button } from "./transport.ts";
import { dashboard } from "./dashboard.ts";

type Row = {
  /** How much is added in a second. */
  rate: Unit<"/s"> | null;
  /** Goes back to 0 and stays there while this is on. */
  reset?: boolean | null;
};

type Result = {
  /** Everything added so far. */
  total: number | null;
};

export default class Accumulate {
  static meta = {
    name: "Accumulate", accent: "#7bbcff",
    description: "Add up a rate over time. At 1 it counts seconds since Reset",
    tags: ["integrate", "integral", "speed", "velocity", "position", "sum", "total", "distance", "travel", "odometer", "per second", "counter",
      "phase", "stopwatch", "timer", "seconds since", "elapsed", "since", "spin", "rotation speed", "slow motion", "faster", "slower"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2.4 11.6a6.8 6.8 0 1 1 13.2 0M9 9.6l3.2-3.4M4 15.5h10"/>
    </svg>`,
  };
  private totals: { sum: number; rest: number; rate: number }[] = [];
  rate: Unit<"/s"> = 1;
  reset = false;
  button = new Button();

  execute(given: readonly Row[]): Result[] {
    const held = this.button.read() || this.button.down;
    this.totals.length = given.length;
    return given.map(({ reset: wired, rate }, i) => {
      const reset = wired || held;
      const previous = this.totals[i];
      const sum = reset ? 0 : previous?.sum ?? 0, more = reset ? 0 : (previous?.rate ?? 0) * delta();
      const next = sum + more, rest = reset ? 0 : (previous?.rest ?? 0) + roundoff(sum, more, next);
      const total = next + rest;
      if (!Number.isFinite(total)) throw "The total is too large. Lower Rate or reset the total.";
      this.totals[i] = { sum: next, rest, rate: reset ? 0 : rate ?? 0 };
      return { total };
    });
  }

  display({ rate, reset }: Row) {
    const { outputs, index } = all<Accumulate>(), total = outputs[index]?.total ?? null;
    return plate(field("rate"), dashboard(rate, total, this.button, reset));
  }
}
