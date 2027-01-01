import type { Seconds } from "@gemma/core";
import { rises } from "@gemma/core/internal.ts";
import { monitor, Signal } from "./detector.ts";

type Row = {
  /** Makes a pulse each time this turns on. */
  trigger: boolean | undefined;
  /** How many seconds the pulse stays on, starting over with each new hit. */
  hold: Seconds<0>;
};

type Result = {
  /** On for a moment each time Trigger turns on. */
  pulse: boolean;
};

export default class TurnsOn {
  static meta = {
    name: "Turns On",
    description: "Give a short pulse the moment a signal goes from off to on",
    accent: "#ffbc73",
    tags: ["edge", "rising edge", "change", "pulse", "event", "stretch pulse"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1 14h7V4h8M5 7l3-3 3 3"/>
    </svg>`,
  };
  hold: Seconds<0> = 0.1;
  private signal = new Signal();

  execute(row: Row): Result {
    const fire = rises(row, { trigger: this.signal.value }, "trigger");
    return { pulse: this.signal.update(row.trigger, row.hold, fire) };
  }

  display({ trigger }: Partial<Row>) {
    return monitor(this.signal, trigger, "rise");
  }
}
