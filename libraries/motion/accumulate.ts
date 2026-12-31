import { delta, type Unit } from "@gemma/core";
import { roundoff } from "@gemma/core/internal.ts";
import { field, plate } from "@gemma/ui";
import { Button } from "./transport.ts";
import { dashboard } from "./dashboard.ts";

type Row = {
  /** How much is added in a second. */
  rate: Unit<"/s">;
  /** Goes back to 0 and stays there while this is on. */
  reset?: boolean;
};

type Result = {
  /** Everything added so far. */
  total: number;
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
  private sum = 0;
  private rest = 0;
  private previous = 0;
  rate: Unit<"/s"> = 1;
  reset = false;
  button = new Button();

  execute({ rate, reset }: Row): Result {
    if (this.button.read() || this.button.down || reset) {
      this.sum = this.rest = this.previous = 0;
      return { total: 0 };
    }
    const more = this.previous * delta(), next = this.sum + more;
    const rest = this.rest + roundoff(this.sum, more, next), total = next + rest;
    if (!Number.isFinite(total)) throw "The total is too large. Lower Rate or reset the total.";
    this.sum = next;
    this.rest = rest;
    this.previous = rate;
    return { total };
  }

  display({ rate, reset }: Partial<Row>, output?: Result) {
    const total = output?.total ?? null;
    return plate(field("rate"), dashboard(rate ?? null, total, this.button, reset));
  }
}
