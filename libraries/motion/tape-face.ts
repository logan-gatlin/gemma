import { gp, typeOf } from "@gemma/core";
import { asClock, clamp, grid, recordKey } from "@gemma/core/internal.ts";
import { canvas, moved, type Pen } from "@gemma/ui";
import { scaleOf } from "./follow.ts";
import type { Strip } from "./take.ts";

const glass = 218, side = 255, height = 150;
const left = 14, right = glass - left, top = 18, bottom = 104, foot = height - 30, wide = right - left, middle = (top + bottom) / 2;

export interface Cut { readonly start: number; readonly end: number }
interface Report {
  readonly recording?: number | null;
  readonly strip: Strip | null;
  readonly cut?: Cut;
  readonly at?: number | null;
  readonly seconds?: number;
  readonly of?: number;
  readonly full: string | null;
}

function curves(p: Pen, { columns, count, every }: Strip) {
  const levels = columns.flat(2), [low, high] = levels.length ? scaleOf(Math.min(...levels), Math.max(...levels)) : [0, 1];
  const x = (i: number) => gp.round(left + wide * clamp(i * every / Math.max(1, count - 1)));
  const y = (n: number) => gp.round(high > low ? bottom - 4 - (n - low) / (high - low) * (bottom - top - 8) : middle);
  const most = Math.max(0, ...columns.map(lanes => lanes.length));
  for (let lane = 0; lane < most; lane++) {
    let path = "";
    columns.forEach((lanes, i) => {
      const range = lanes[lane];
      if (!range) return;
      path += `${columns[i - 1]?.[lane] ? "L" : "M"}${x(i)} ${y(range[0])}`;
      if (range[1] !== range[0]) path += `V${y(range[1])}`;
    });
    p.path(path, { stroke: "cable", width: lane ? 1.4 : 2.2, opacity: lane ? 0.45 : 1 });
  }
}

export function deck({ shown, error }: { readonly shown?: Report; readonly error?: string | null }, file: string | undefined, down: boolean, trim: Cut & { readonly of: number }) {
  const { recording = null, strip, cut, at = null, seconds = 0, of = 0, full } = shown ?? {};
  const on = recording !== null, live = !!typeOf("value") && !file, x = (time: number) => left + wide * clamp(time / seconds);
  const panel = canvas(292, height, p => {
    p.rect(0, 0, glass, height, "glass");
    p.rect(side - 22, height - 38, 44, 30, { fill: "key", onPress: !!file && !typeOf("file") && { file: "" } },
      () => p.path("M248 128L255 121L262 128ZM248 131h14v3h-14Z", { fill: "bright" }));
    if (error) return void p.show(null, 0, 0, glass, height);
    grid(p, left, top, right, bottom);
    if (strip) curves(p, strip);
    else if (live) {
      p.path([[left, middle], [right - 8, middle]], { stroke: "cable", width: 2.2, glow: 3 });
      p.path(`M${right} ${middle}l-6 -4v8Z`, { fill: "cable" });
    } else p.show(null, left, top, wide, bottom - top);
    if (on || live && !cut) {
      const color = on ? "fault" : "cable";
      p.show(true, left - 3, foot + 5, 18, 12, { color });
      p.show(on ? recording : "Live", left + 18, foot, 100, 22, asClock({ color: on ? "bright" : color, size: 14, align: "start" }));
      if (on) {
        p.path([[right, top - 4], [right, bottom + 4]], { stroke: color, width: 1.6 });
        p.show(600, right - 70, foot, 70, 22, asClock({ color: "quiet", size: 13, align: "end" }));
      }
    } else if (strip && file && cut) {
      const a = x(cut.start), b = x(cut.end), least = seconds / of;
      for (const [from, to] of [[left, a], [b, right]]) if (to > from) p.rect(from, top - 4, to - from, bottom - top + 8, "#0d1518b0");
      p.path(`M${a} ${bottom + 4}V${top - 4}H${b}V${bottom + 4}`, { stroke: "hand", width: 1.6 });
      if (at !== null) p.path(`M${x(cut.start + at)} ${top - 4}V${bottom + 4}`, { stroke: "bright", width: 1.6 });
      p.show(full || at, left, foot, 90, 22, asClock({ size: 14, color: full ? "hand" : "bright", align: "start" }));
      p.show(cut.end - cut.start, right - 90, foot, 90, 22, { ...cut.end - cut.start < 1 ? { unit: "s" } : asClock({}), size: 14, color: "quiet", align: "end" });
      for (const key of ["start", "end"] as const) {
        const limits = key === "start" ? { min: 0, max: cut.end - least } : { min: cut.start + least, max: seconds };
        p.circle(x(cut[key]), key === "start" ? top - 4 : bottom + 4, 9, { id: key, fill: "handle", color: "hand", cursor: "ew-resize",
          onDrag: { trim: ({ dx }) => dx ? { ...cut, of, [key]: moved(cut[key], dx, seconds / wide, limits) } : trim } });
      }
    }
  }).relative().child(recordKey(side, 48, on, down).onDrag({ recordPressed: ({ held }) => held }).cursor("pointer"));
  panel.ports({ input: "value", at: 1 / 6 }).ports({ input: "record", at: 1 / 2 });
  if (!typeOf("progress")) panel.ports({ input: "time", at: 5 / 6 });
  return panel.ports({ output: "value", at: 1 / 3 }).ports({ output: "duration", at: 5 / 6 });
}
