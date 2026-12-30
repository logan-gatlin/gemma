import { all, type Seconds } from "@gemma/core";
import { monitor, Signal } from "./detector.ts";

type Row = {
  /** The value to watch. */
  value: unknown;
  /** How many seconds the pulse stays on, starting over with each new hit. */
  hold: Seconds<0> | null;
};

type Result = {
  /** On for a moment each time the value changes. */
  pulse: boolean | null;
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
  private signals: Signal[] = [];
  known = new Map<string | number, Signal>();

  execute(given: readonly Row[]): Result[] {
    const limit = Math.max(2, Math.min(512, Math.floor(65536 / given.length)));
    const ids = new Map<string | number, Signal>();
    let keyed = given.length > 0;
    for (const { value } of given) {
      const id = value && typeof value === "object" && "id" in value ? value.id : undefined;
      if (typeof id !== "string" && typeof id !== "number" || ids.has(id)) {
        keyed = false;
        ids.clear();
        break;
      }
      ids.set(id, this.known.get(id) ?? new Signal());
    }
    this.known = ids;
    this.signals.length = given.length;
    const order = ids.values();
    return given.map(({ value, hold }, i) => {
      const signal = this.signals[i] = (keyed ? order.next().value : this.signals[i]) ?? new Signal();
      return { pulse: signal.update(value, hold, signal.value !== undefined && value !== signal.value, limit) };
    });
  }

  display({ value }: Row) {
    return monitor(this.signals[all().index], value, "change");
  }
}
