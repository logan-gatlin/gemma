import type { Seconds } from "@gemma/core";
import { monitor, Signal } from "./detector.ts";

type Row = {
  /** The value to watch. */
  value: unknown;
  /** How many seconds the pulse stays on, starting over with each new hit. */
  hold: Seconds<0>;
};

type Result = {
  /** On for a moment each time the value changes. */
  pulse: boolean;
};

export default class Changed {
  static meta = {
    name: "Changed",
    description: "Pulse when a value changes",
    accent: "#ffbc73",
    tags: ["edge", "change", "pulse", "event"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1 13h4V5h4v8h4V5h4"/>
    </svg>`,
  };
  hold: Seconds<0> = 0.1;
  private signal = new Signal();

  execute({ value, hold }: Row): Result {
    const before = this.signal.value;
    return { pulse: this.signal.update(value, hold, before !== undefined && value !== before) };
  }

  display({ value }: Partial<Row>) {
    return monitor(this.signal, value, "change");
  }
}
