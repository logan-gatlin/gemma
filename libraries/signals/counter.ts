import { all } from "@gemma/core";
import { resetKey, rises, plugged } from "@gemma/core/internal.ts";
import { canvas, plate } from "@gemma/ui";

type Row = {
  /** Adds one each time this turns on. */
  trigger: boolean | null;
  /** Goes back to 0 and stays there while this is on. */
  reset?: boolean | null;
};

type Result = {
  /** The count so far. */
  total: number | null;
};

export default class Counter {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M3 4v10M7 4v10M11 4v10M15 4v10M1 13L17 5"/>
    </svg>`,
    accent: "#61e3c2",
    name: "Counter", description: "Count how often a signal turns on, until reset",
    tags: ["add", "rise", "count", "pulse count", "reset", "increment", "tally", "clicks", "how many times", "presses"],
  };
  reset = false;
  private totals: number[] = [];
  private triggers: (boolean | null)[] = [];

  execute(given: readonly Row[]): Result[] {
    this.totals = given.map((row, i) => row.reset ? 0 : (this.totals[i] ?? 0) + Number(rises(row, { trigger: this.triggers[i] }, "trigger")));
    this.triggers = given.map(({ trigger }) => trigger);
    return this.totals.map(total => ({ total }));
  }

  display({ trigger, reset }: Row) {
    const total = this.totals[all().index] ?? 0;
    return plate(canvas(180, 80, p => {
      p.show(trigger ?? false, 0, 0, 36, 34);
      if (plugged("reset")) p.show(reset, 0, 44, 36, 36);
      else p.show("↺", 0, 44, 36, 36, resetKey(reset));
      p.show(total, 44, 0, 136, 80, { size: 38, fill: "glass" });
    }).ports({ input: "trigger", at: 0.21 }).ports({ input: "reset", at: 0.78 }).ports({ output: "total" }));
  }
}
