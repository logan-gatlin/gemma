import type { Pen } from "@gemma/ui";
import type { Heard } from "@gemma/core/internal.ts";
import { loudness } from "./analysis.ts";

export const width = 212;
const count = 17, columns = [148, 176];

const steps = (strength: number) => Math.ceil(count * loudness(strength));

export function measure({ rate, samples }: Heard) {
  const peaks = [0, 0], recent = Math.max(0, samples.length - 2 * Math.round(0.05 * rate)), levels = [0, 0];
  for (let i = 0; i < samples.length; i++) {
    const n = Math.abs(samples[i]), side = i & 1;
    if (n > peaks[side]) peaks[side] = n;
    if (i >= recent && n > levels[side]) levels[side] = n;
  }
  return [...levels.map(steps), ...peaks.map(steps), Math.round(20 * Math.min(1, Math.max(...levels)) ** 0.7) / 20];
}

export function lamps(p: Pen, count: number, lit: (i: number) => boolean, mark: (i: number) => string, width: number) {
  const marks: Record<string, string> = {};
  for (let i = 0; i < count; i++) {
    const color = !lit(i) ? "#2b3d41" : i >= 0.92 * count ? "fault" : i >= 0.76 * count ? "hand" : "cable";
    marks[color] = (marks[color] ?? "") + mark(i);
  }
  for (const [stroke, d] of Object.entries(marks)) p.path(d, { stroke, width });
}

export function meter(p: Pen, tall: number, [left, right, highLeft, highRight]: readonly number[]) {
  const step = (tall - 22) / (count - 1);
  p.rect(columns[0] - 12, 0, width - columns[0] + 12, tall, "glass");
  [[left, highLeft], [right, highRight]].forEach(([level, high], side) => {
    lamps(p, count, i => i < level || i === high - 1, i => `M${columns[side]} ${(tall - 11 - i * step).toFixed(1)}h22`, 3.4);
  });
}
