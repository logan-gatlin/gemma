import { gp, type Vector2 } from "@gemma/core";
import { rises } from "@gemma/core/internal.ts";
import { canvas, plate, travel } from "@gemma/ui";
import { reading } from "./reading.ts";

const width = 196, height = 118, slip = 88, left = 42, right = width - 8, top = 62;

type Row<T> = {
  /** The value to take over. */
  value: T | undefined;
  /** Takes over the value each time this turns on. */
  trigger: boolean | undefined;
};

type Result<T> = {
  /** The value taken over last. */
  stored: T;
};

export default class CaptureValue<T> {
  static meta = {
    name: "Capture Value",
    accent: "#61e3c2",
    description: "Take over a value whenever Trigger turns on, and keep it",
    tags: ["store", "sample", "sample and hold", "edge", "memory", "state", "capture", "timestamp", "time"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.8 4h14.4M4.4 4v11.4l1.6-1.5 1.5 1.5L9 13.9l1.5 1.5 1.5-1.5 1.6 1.5V4M7 8.4h4"/>
    </svg>`,
  };

  private before?: boolean;
  private stored?: T;

  execute(row: Row<T>): Result<T> | undefined {
    if (row.value !== undefined && rises(row, { trigger: this.before }, "trigger")) this.stored = row.value;
    this.before = row.trigger;
    if (this.stored !== undefined) return { stored: this.stored };
  }

  display({ value, trigger }: Partial<Row<T>>, output?: Result<T>) {
    const { stored } = output ?? {};
    return plate(canvas(width, height, p => {
      p.rect(0, 0, width, 38, "glass");
      reading(p, value, 10, 19, width - 20, 30, 21);
      p.show(trigger ?? false, 0, slip - 12, 28, 24);
      p.rect(left - 8, 48, width - left + 8, 24, "hole");
      p.rect(left - 5, 50, width - left + 2, 17, { radius: 4, fill: ["#4a5559", "#0b1012"] });
      const end = travel("paper", stored === undefined ? 69 : 112);
      const teeth = Array.from({ length: 31 }, (_, i): Vector2 => [right - i * (right - left) / 30, end - i % 2 * 2.6]);
      p.path(gp.trail([[left, top], [right, top], ...teeth], true), { fill: "#f6f3e6", lift: 1.5 });
      p.rect(left, top, right - left, Math.min(end - top - 3, 9), ["#2b282280", "#2b282200"]);
      if (stored !== undefined && end >= top + 38) reading(p, stored, left + 7, end - 24, right - left - 14, 28, 21, "#2b2822");
    }).ports({ input: "value", at: 19 / height }).ports({ input: "trigger", output: "stored", at: slip / height }));
  }
}
