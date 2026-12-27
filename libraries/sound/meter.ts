import type { Pen } from "@gemma/ui";
import type { Sound } from "@gemma/core";
import { loudness } from "./analysis.ts";

export const width = 212;
const count = 17, columns = [148, 176];

const steps = (strength: number) => Math.ceil(count * loudness(strength));

export interface Peaks { rate: number; left: Float32Array; right: Float32Array }

export function peaks({ rate, samples }: Sound, previous?: Peaks, window = 8192): Peaks {
  const frames = samples.length / 2;
  function channel(side: number, old?: Float32Array) {
    const found: number[] = [];
    let high = 0;
    for (let age = 0; age < Math.min(window, frames); age++) {
      const n = Math.abs(samples[2 * (frames - age - 1) + side]);
      if (n > high) found.push(age, high = n);
    }
    if (old && previous?.rate === rate) for (let i = 0; i < old.length; i += 2) {
      const age = frames + old[i];
      if (age >= window) break;
      if (old[i + 1] > high) found.push(age, high = old[i + 1]);
    }
    return Float32Array.from(found);
  }
  return { rate, left: channel(0, previous?.left), right: channel(1, previous?.right) };
}

export function measure({ rate, left, right }: Peaks) {
  const recent = Math.round(0.05 * rate);
  function level(values: Float32Array) {
    for (let i = values.length - 2; i >= 0; i -= 2) if (values[i] < recent) return values[i + 1];
    return 0;
  }
  const l = level(left), r = level(right);
  return [steps(l), steps(r), steps(left.at(-1) ?? 0), steps(right.at(-1) ?? 0), Math.round(20 * Math.min(1, Math.max(l, r)) ** 0.7) / 20];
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
