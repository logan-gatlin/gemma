import type { Color } from "@gemma/core";
import { boundedColor } from "@gemma/graphics/stops.ts";
import { canvas } from "@gemma/ui";

const { floor, max, min } = Math;
export const bars = 120;
export interface Bars { readonly values: readonly (Color | number | null)[]; readonly top: number }
export function barsOf(list: Bars["values"]): Bars {
  const count = min(list.length, bars);
  return { values: Array.from({ length: count }, (_, i) => list[floor(i * list.length / count)]), top: list.reduce<number>((top, n) => typeof n === "number" ? max(top, n) : top, 1) };
}
export function strip(width: number, { values, top }: Bars) {
  return canvas(width, 30, p => {
    p.rect(0, 0, width, 30, "glass");
    const count = values.length, step = (width - 16) / count;
    for (let i = 0; i < count; i++) {
      const value = values[i], x = 8 + i * step;
      if (typeof value === "number") {
        const h = max(1, 20 * max(0, value) / top);
        p.rect(x, 25 - h, step - min(1.4, step * 0.3), h, "cable");
      } else if (value) p.rect(x, 6, step + (i < count - 1 ? 0.3 : 0), 18, boundedColor(value));
    }
  });
}
