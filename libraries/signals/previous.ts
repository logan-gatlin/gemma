import { all } from "@gemma/core";
import { canvas, plate } from "@gemma/ui";
import { reading } from "./reading.ts";

type Row<T> = {
  /** The value to watch. */
  value: T | null;
};

type Result<T> = {
  /** What the value was before its last change. */
  previous: T | null;
};

export default class Previous<T> {
  static meta = {
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 2.5h15v13h-15ZM4 5v0M8 5v0M12 5v0M4 13v0M8 13v0M12 13v0M14.5 5v0M14.5 13v0"/>
      <path d="M12 9H6M8 7 6 9l2 2"/>
    </svg>`,
    accent: "#61e3c2",
    name: "Previous",
    description: "The value from before the last change",
    tags: ["last", "before", "earlier", "old", "past", "history", "delta", "memory", "change", "difference", "moment ago"],
  };

  private history: { current: T | null; previous: T | null }[] = [];

  execute(given: readonly Row<T>[]): Result<T>[] {
    this.history.length = given.length;
    return given.map(({ value }, i) => {
      const entry = this.history[i] ??= { current: null, previous: null };
      if (entry.current !== value) {
        entry.previous = entry.current;
        entry.current = value;
      }
      return { previous: entry.previous };
    });
  }

  display({ value }: Row<T>) {
    const view = all<Previous<T>>(), { previous } = view.outputs[view.index] ?? {};
    return plate(canvas(212, 56, p => {
      p.rect(0, 0, 212, 56, "hole");
      p.rect(1, 5, 210, 46, ["#fefbf3", "#eee8cf"]);
      for (let x = 10; x < 212; x += 12) for (const y of [11, 45]) p.circle(x, y, 2, "#171e20");
      for (let y = 9; y < 48; y += 5) p.rect(106, y, 1, 2.4, "#a39d89");
      for (const x of [1, 198]) p.rect(x, 5, 13, 46, ["#171e2080", "#171e2000", x === 1 ? 90 : 270]);
      reading(p, value, 12, 28, 82, 28, 20);
      reading(p, previous, 116, 28, 81, 28, 20);
    }).ports({ input: "value", output: "previous" }));
  }
}
