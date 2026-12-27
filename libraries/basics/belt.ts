import type { Kind } from "@gemma/core";
import { travel, type Pen } from "@gemma/ui";
import { chip } from "./lists.ts";

export const width = 212, middle = width / 2, tall = 62, row = 25;

interface Belt {
  readonly list: readonly unknown[]; readonly kind: Kind; readonly place: number | null; readonly pitch: number;
  readonly preview: boolean; readonly color: string; readonly taken?: ReadonlySet<number | null>; readonly lift?: number; readonly dim?: boolean;
}

export function belt(p: Pen, top: number, { list, kind, place, pitch, preview, color, taken = new Set([place]), lift = 0, dim }: Belt) {
  const y = top + row, roll = travel("roll", place ?? 0), reach = middle / pitch + 0.5, seats: { i: number; far: number }[] = [];
  for (let i = Math.max(0, Math.ceil(roll - reach)); i <= Math.min(list.length - 1, roll + reach); i++) seats.push({ i, far: Math.abs(i - roll) });
  p.rect(0, top, width, tall, "glass");
  if (!list.length) return p.show(null, 0, y - 13, width, 26);
  if (lift) p.rect(middle - pitch / 2 + 2, y - 15, pitch - 4, 30, { fill: "#0b1113", radius: 4 });
  p.rect(4, 0, width - 8, top + tall, {}, () => {
    for (const { i, far } of seats.sort((a, b) => b.far - a.far)) {
      const x = middle + (i - roll) * pitch, near = lift && place !== null ? Math.max(0, 1 - far) : 0, up = near * near * (3 - 2 * near);
      chip(p, list[i], x, y - lift * up, pitch - 6 + (94 - pitch) * up, 27 + 9 * up, kind, preview ? 0.48 : dim && i !== place ? 0.58 : 1);
      if (x > 10 && x < width - 10) p.show(String(i), x - pitch / 2, top + 42, pitch, 16, { color: taken.has(i) ? color : "quiet", size: 11 });
      if (taken.has(i) && i !== place) p.rect(x - pitch / 2 + 6, top + 41, pitch - 12, 2, color);
    }
  });
  if (place !== null) p.rect(middle - pitch / 2, y - 17, pitch, 34, { stroke: color, width: 2, radius: 4 });
}
