import { instruments } from "@gemma/core";

export const width = 212;
const count = 17, columns = [148, 176], quietest = -48;

const steps = level => level > 0 ? Math.max(0, Math.min(count, Math.ceil(count * (1 - 20 * Math.log10(level) / quietest)))) : 0;

export function measure({ rate, samples }) {
  const peaks = [0, 0], recent = Math.max(0, samples.length - 2 * Math.round(0.05 * rate)), levels = [0, 0];
  for (let i = 0; i < samples.length; i++) {
    const n = Math.abs(samples[i]), side = i & 1;
    if (n > peaks[side]) peaks[side] = n;
    if (i >= recent && n > levels[side]) levels[side] = n;
  }
  return [...levels.map(steps), ...peaks.map(steps), Math.round(20 * Math.min(1, Math.max(...levels)) ** 0.7) / 20];
}

export function meter(p, tall, [left, right, highLeft, highRight]) {
  const { mint, amber, red } = instruments, step = (tall - 22) / (count - 1), dark = "#2b3d41";
  p.well(columns[0] - 12, 0, width - columns[0] + 12, tall);
  [[left, highLeft], [right, highRight]].forEach(([level, high], side) => {
    const bars = {};
    for (let i = 0; i < count; i++) {
      const color = i < level || i === high - 1 ? i > count - 2 ? red : i > count - 5 ? amber : mint : dark;
      bars[color] = (bars[color] ?? "") + `M${columns[side]} ${(tall - 11 - i * step).toFixed(1)}h22`;
    }
    for (const [color, d] of Object.entries(bars)) p.draw.path(d, { stroke: color, strokeWidth: 3.4 });
  });
}
