import { gp, instruments, ui, type Tools } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { scaleOf } from "./follow.ts";
import type { Strip } from "./take.ts";

const glass = 218, side = 255;
export const width = 292, height = 150;
const left = 14, right = glass - 14, top = 16, bottom = 104, foot = height - 8, wide = right - left, middle = (top + bottom) / 2;

export interface Cut { readonly start: number; readonly end: number }
export interface Trim { readonly key: keyof Cut; readonly cut: Cut; readonly seconds: number; readonly of: number; readonly unit: number }
export interface Report {
  readonly recording?: number | null;
  readonly strip: Strip | null;
  readonly cut?: Cut;
  readonly at?: number | null;
  readonly seconds?: number;
  readonly of?: number;
  readonly full: string | null;
}
interface Deck {
  readonly report: Report | null;
  readonly error: string | null;
  readonly file: string | undefined;
  readonly ejects: boolean;
  readonly live: boolean;
  readonly down: boolean;
}

function curves({ columns, count, every }: Strip, end: number) {
  const levels = columns.flat(2), [low, high] = levels.length ? scaleOf(Math.min(...levels), Math.max(...levels)) : [0, 1];
  const at = (i: number) => left + (end - left) * Math.min(1, i * every / Math.max(1, count - 1)), y = (n: number) => bottom - 4 - (n - low) / (high - low) * (bottom - top - 8);
  const most = Math.max(0, ...columns.map(lanes => lanes.length));
  return Array.from({ length: most }, (_, lane) => {
    let path = "", held = false;
    columns.forEach((lanes, i) => {
      const range = lanes[lane];
      if (range) for (const n of range[0] === range[1] ? [range[0]] : range) {
        path += `${held ? "L" : "M"}${gp.round(at(i))} ${gp.round(y(n))}`;
        held = true;
      }
      else held = false;
    });
    return path;
  });
}

const eject = ({ draw }: Tools, x: number, y: number, fill: string) =>
  draw.path(`M${x - 7} ${y + 1.5}L${x} ${y - 6}L${x + 7} ${y + 1.5}ZM${x - 7} ${y + 4}h14v2.6h-14Z`, { fill });

export function deck({ report, error, file, ejects, live, down }: Deck) {
  const { mint, red, amber, ivory, low, dim } = instruments, { recording = null, strip = null, cut = null, at = null, seconds = 0, of = 0, full = null } = report ?? {};
  const on = recording !== null, x = (time: number) => left + wide * clamp(time / seconds);
  const taken = !error && !on && !!file && strip && cut;
  const panel = instruments.face(width, height, p => {
    p.well(0, 0, glass, height);
    if (error) instruments.complain(p, error, glass, height);
    else {
      p.graticule(left, top, right, bottom, 8, 4);
      if (strip) curves(strip, right).forEach((path, i) => p.path(path, i ? mint + "70" : mint, i ? 1.4 : 2.2));
      else if (live && !file) {
        p.trace(`M${left} ${middle}H${right - 6}`, mint, 2.2);
        p.head(right - 8, middle, 0, mint);
      } else p.line(glass / 2 - 7, middle, glass / 2 + 7, middle, dim, 2.4);
      if (on) {
        p.line(right, top - 4, right, bottom + 4, red, 1.6);
        p.lamp(true, left + 5, foot - 5, 5, red);
        p.text(instruments.clockText(recording, 1), left + 16, foot, ivory, 13, "start");
        p.text("up to 10 min", right, foot, low, 11, "end");
      } else if (taken) {
        const [a, b] = [x(cut.start), x(cut.end)];
        for (const [from, to] of [[left, a], [b, right]]) if (to - from > 0.5) p.draw.rect(from, top - 4, to - from, bottom - top + 8, { fill: "#0d1518b0" });
        p.path(`M${a} ${bottom + 4}V${top - 5}H${b}V${bottom + 4}`, amber, 1.6);
        for (const x of [a, b]) p.bead(x, bottom + 4, 6.5, false, amber);
        if (at !== null) p.line(x(cut.start + at), top - 4, x(cut.start + at), bottom + 4, ivory, 1.6);
        instruments.reelFoot(p, { width: glass - 4, base: foot, seconds: cut.end - cut.start, at });
        if (full) p.text("Full: " + full, left, foot, amber, 11, "start");
      } else if (live) {
        p.lamp(true, left + 5, foot - 5, 5, mint);
        p.text("Live", left + 16, foot, mint, 13, "start");
      }
    }
    instruments.recordKey(p, side, 48, on, down);
  });
  const parts = [panel, instruments.recordSpot(side, 48).onPress(ui.hold("recordPressed")),
    instruments.keyBed([[ui.set("file", ""), eject, !ejects]], 44, 30).absolute().left(side - 22).top(height - 38)];
  if (taken) for (const key of ["start", "end"] as const)
    parts.push(instruments.grip([x(cut[key]), bottom + 4], "trim", { key, cut, seconds, of, unit: seconds / wide }).id(key).cursor("ew-resize"));
  return ui.fixed(width, height, gp.div().relative().size(width, height).children(parts));
}
