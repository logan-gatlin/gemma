import { plugged } from "@gemma/core/internal.ts";
import { gp } from "@gemma/core";
import { canvas, moved, row, steady, travel } from "@gemma/ui";

const width = 252, height = 192;
const left = 13, right = width - 13, top = 30, bottom = height - 35, scale = height - 14;
const rowsMost = 34;

function scaleOf(total: number) {
  const step = total > 1e-9 ? gp.roundUp(total / 10) : 0.01;
  return { step, span: Math.max(1, Math.ceil(total / step)) * step };
}

export interface Plan { readonly delays: readonly number[]; readonly factors: readonly number[]; readonly length: number; readonly total: number }
interface Sheet {
  readonly plan: Plan | null;
  readonly delay: number | null;
  readonly elapsed: number | null;
  readonly progress: readonly (number | null)[] | null;
  readonly preview: boolean;
  readonly picked: number | null;
}

const none = { delays: [], factors: [], length: 0, total: null };

export function runSheet({ plan, delay, elapsed, progress, preview, picked }: Sheet) {
  const { delays, factors, length, total } = plan ?? none;
  const each = !plugged("each"), shift = !plugged("delay");
  const count = delays.length, rows = Math.min(count, rowsMost);
  const at = Array.from({ length: rows }, (_, i) => rows === count ? i : Math.round(i * (count - 1) / (rows - 1)));
  const pitch = rows ? Math.min(25, (bottom - top) / rows) : 0, y0 = (top + bottom) / 2 - pitch * rows / 2;
  const bar = pitch * 0.72;
  const { step, span } = steady(scaleOf(total ?? 0), old => old.span >= (total ?? 0)), unit = travel("span", span) / (right - left);
  const x = (time: number) => left + time / unit;
  const bars = at.map((index, i) => ({
    index, start: x(delays[index]), end: x(delays[index] + length),
    y: y0 + pitch * (i + 0.5), value: progress?.[index] ?? null, factor: factors[index],
  }));
  const sheet = canvas(width, height, p => {
    p.rect(0, 0, width, height, "paper");
    for (let i = 0; i <= 10 && x(i * step) <= right + 1; i++) {
      const tick = x(i * step);
      p.path([[tick, 19], [tick, bottom + 7]], { stroke: "#5f97a849" });
      p.path([[tick, 14], [tick, 21]], { stroke: "quiet" });
    }
    p.path(`M${left} 18H${right}M${left} ${bottom + 7}H${right}`, { stroke: "quiet" });
    if (!count) p.show(null, 0, top, width, bottom - top);
    for (const { start, end, y, value, factor } of bars) {
      const w = Math.max(2, end - start), radius = Math.min(3, bar / 3, w / 2), filled = w * (value ?? 0);
      p.rect(start, y - bar / 2, w, bar, { radius, fill: "#a6c6bb" });
      if (filled) p.rect(start, y - bar / 2, filled, bar, { radius: Math.min(radius, filled / 2), fill: "#1b9579" });
      if (pitch >= 12) {
        p.rect(start, y - bar / 2, w, bar, { radius, stroke: "#305e55" });
        if (factor && shift && w > 18) p.circle(start + 6, y, 2, "#254d45");
        if (each) {
          const edge = Math.max(start + 1, end - 3);
          for (const x of w > 11 ? [edge - 3, edge] : [edge]) p.path([[x, y - bar / 3], [x, y + bar / 3]], { stroke: "#284840", width: 1.4 });
        }
      }
      const cut = Math.max(start + 2, end - 10);
      if (factor && delay !== null) p.rect(start - 7, y - pitch / 2, cut - start + 7, pitch, {
        cursor: "grab", onDrag: ({ dx }) => ({ delay: moved(delay, dx, unit / factor) }),
      });
      p.rect(cut, y - pitch / 2, end - cut + 8, pitch, { cursor: "ew-resize", onDrag: ({ dx }) => ({ each: moved(length, dx, unit, { min: 0 }) }) });
    }
    if (preview && count) p.rect(2, top, width - 4, bottom - top, { fill: "#fffbed", opacity: 0.38 });
    if (picked !== null) for (const { index, y } of bars) {
      const radius = Math.min(4, pitch * 0.35);
      p.circle(7, y, radius, { fill: picked === index ? "fault" : "quiet" });
      p.rect(0, y - pitch / 2, 15, pitch, { cursor: "pointer", onPress: { item: index } });
    }
    if (total !== null) {
      p.show("0", left, scale - 2, undefined, undefined, { size: 12, align: "start" });
      p.show(span, right - 175, scale - 2, 175, undefined, { unit: "s", size: 12, align: "end" });
    }
    if (elapsed !== null && count) {
      const cursor = Math.max(left, Math.min(right, x(elapsed)));
      p.path([[cursor, 12], [cursor, bottom + 7]], { stroke: "fault", width: 1.8 });
      p.path(`M${cursor - 4} ${bottom + 9}l4 -6 4 6Z`, { fill: "fault" });
    }
  });
  const gauge = 92, split = height - 30, middle = (top + bottom) / 2;
  const readings = canvas(gauge, height, p => {
    const edge = gauge - 15, color = preview || total === null ? "quiet" : "cable";
    p.rect(0, 0, gauge, split - 3, "glass");
    p.rect(0, split, gauge, height - split, "glass");
    for (const { y, value } of bars) {
      if (pitch >= 14) p.show(value, 8, y, edge - 14, undefined, { size: 13, align: "end", color });
      else {
        p.rect(8, y - bar / 2, edge - 14, bar, "faint");
        if (value) p.rect(8, y - bar / 2, (edge - 14) * value, bar, color);
      }
    }
    if (bars.length) p.path(`M${edge - 2} ${bars[0].y - bar / 2}h5V${bars[bars.length - 1].y + bar / 2}h-5M${edge + 3} ${middle}H${gauge - 3}`, { stroke: "quiet", width: 1.4 });
    else p.show(null, 0, top, gauge, bottom - top);
    p.show(total, 6, split, gauge - 14, 30, { unit: "s", size: 14, color, align: "end" });
  }).ports({ output: "progress", at: middle / height }).ports({ output: "totalDuration", at: (split + 15) / height });
  return row(sheet, readings);
}
