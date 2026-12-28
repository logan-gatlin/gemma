import type { Color } from "@gemma/core";
import { rgba } from "@gemma/graphics/stops.ts";
import { canvas } from "@gemma/ui";

const { floor, max, min } = Math;
export const bars = 120;
export function strip(width: number, values: readonly (Color | number | null)[]) {
  return canvas(width, 30, p => {
    p.rect(0, 0, width, 30, "glass");
    const top = values.reduce<number>((top, n) => typeof n === "number" ? max(top, n) : top, 1);
    const count = min(values.length, bars), step = (width - 16) / count;
    for (let i = 0; i < count; i++) {
      const value = values[floor(i * values.length / count)], x = 8 + i * step;
      if (typeof value === "number") {
        const h = max(1, 20 * max(0, value) / top);
        p.rect(x, 25 - h, step - min(1.4, step * 0.3), h, "cable");
      } else if (value) p.rect(x, 6, step + (i < count - 1 ? 0.3 : 0), 18, rgba(value));
    }
  });
}
