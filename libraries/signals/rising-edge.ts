import { all, type Seconds } from "@gemma/core";
import { rises } from "@gemma/core/internal.ts";
import { monitor, Signal } from "./detector.ts";

type Row = {
  /** Makes a pulse each time this turns on. */
  trigger: boolean | null;
  /** How many seconds the pulse stays on, starting over with each new hit. */
  hold: Seconds<0> | null;
};

type Result = {
  /** On for a moment each time Trigger turns on. */
  pulse: boolean | null;
};

export default class RisingEdge {
  static meta = {
    name: "Rising Edge",
    description: "Pulse when a signal turns on",
    accent: "#ffbc73",
    tags: ["edge", "change", "pulse", "event", "stretch pulse"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1 14h7V4h8M5 7l3-3 3 3"/>
    </svg>`,
  };
  hold: Seconds<0> = 0.1;
  private signals: Signal[] = [];

  execute(given: readonly Row[]): Result[] {
    this.signals.length = given.length;
    const limit = Math.max(2, Math.min(512, Math.floor(65536 / given.length)));
    return given.map((row, i) => {
      const signal = this.signals[i] ??= new Signal();
      return { pulse: signal.update(row.trigger, row.hold, rises(row, { trigger: signal.value }, "trigger"), limit) };
    });
  }

  display({ trigger }: Row) {
    return monitor(this.signals[all().index], trigger, "rise");
  }
}
