import { gp } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { canvas, column, field, plate, readout, row } from "@gemma/ui";
import { isSound } from "./sounds.ts";

const width = 234, band = 34, start = band / 2, span = 96, height = band + span, dial = 104, x = 58;
const at = (part: number) => start + part * span;

function graduations(a: unknown, b: unknown, margin: number, emit: (offset: number, length: number) => void) {
  if (typeof a !== "number" || typeof b !== "number" || !Number.isFinite(a) || !Number.isFinite(b) || a === b) return;
  const distance = b - a;
  if (!Number.isFinite(distance)) return graduations(a / 10, b / 10, margin, emit);
  const exponent = Math.ceil(Math.log10(Math.abs(distance)) - Math.log10(span * 5 / 2));
  const unit = Math.max(Number.MIN_VALUE, 10 ** exponent), pixels = unit / distance * span;
  const phase = (a % (100 * unit)) / unit, end = phase + span / pixels, extra = margin / Math.abs(pixels);
  const first = Math.ceil(Math.min(phase, end) - extra), last = Math.floor(Math.max(phase, end) + extra);
  for (let n = first; n <= last; n++) {
    const offset = (n - phase) * pixels, multiple = [100, 50, 10, 5, 1].find(multiple => n % multiple === 0) ?? 1;
    const length = Math.min(34, 12 + 10 * Math.log2(Math.abs(pixels) * multiple / 4));
    const clearance = Math.min(Math.abs(offset), Math.abs(span - offset));
    const visible = length * clamp((clearance - 1.5) / 2);
    if (visible > 2) emit(offset, visible);
  }
}

type End = readonly [name: string, value: unknown];
type Share = number | null | undefined;
const end = ([name, value]: End) => (isSound(value) ? readout(value).ports({ input: name }) : field(name)).width(width - dial - 7).height(band).fontSize(17);

export function passage([input, value]: End, [output, result, error]: readonly [string, unknown, (string | null)?], wide = width) {
  return canvas(wide, 40, p => {
    p.rect(0, 0, wide, 40, "glass");
    if (error) return void p.show(error, 8, 0, wide - 16, 40, { color: "fault", size: 14 });
    p.show(value, 10, 4, 92, 32, { size: 17, align: "start" });
    p.path("M110 20h14m-5-5l5 5-5 5", { stroke: "quiet", width: 1.6 });
    p.show(result, 132, 4, wide - 142, 32, { size: 19, align: "end" });
  }).ports({ input, output });
}

export function rangePanel(from: End, first: End, last: End, to: readonly [string, unknown, (string | null)?], part: Share, given?: Share) {
  const stops = given !== undefined;
  const rail = canvas(dial, height, p => {
    p.rect(0, 0, dial, height, "hole");
    p.rect(3, 3, dial - 6, height - 6, "paper");
    if (stops) for (const y of [3, at(1)]) {
      let hatch = "";
      for (let i = 6; i < dial + 11; i += 6) {
        const low = Math.max(0, i - dial + 3), high = Math.min(start - 3, i - 3);
        hatch += `M${i - low} ${y + low}L${i - high} ${y + high}`;
      }
      p.rect(3, y, dial - 6, start - 3, "#4a525240");
      p.path(hatch, { stroke: "quiet" });
    }
    let ticks = "", margin = "";
    graduations(first[1], last[1], stops ? 0 : 10, (offset, length) => {
      const tick = `M${gp.point([x, start + offset])}h-${length.toFixed(2)}`;
      if (offset < 0 || offset > span) margin += tick;
      else ticks += tick;
    });
    for (const y of [start, at(1)]) p.path([[4, y], [stops ? dial - 4 : x + 14, y]], { stroke: "bright", width: 1.5 });
    if (!stops) {
      for (let i = 1; i < 10; i++) ticks += `M${x} ${at(i / 10)}h${i === 5 ? 11 : 6}`;
      for (const n of [0, 1]) p.show(String(n), x + 26, at(n), undefined, undefined, { size: 15 });
    }
    p.path([[x, stops ? start : 5], [x, stops ? at(1) : height - 5]], { stroke: "bright", width: 1.2 });
    if (ticks) p.path(ticks, { stroke: "bright" });
    if (margin) p.path(margin, { stroke: "faint" });
    const needle = (share: number, opacity: number) => {
      const y = clamp(at(share), 6, height - 6);
      p.path([[x - 29, y], [x + 13, y]], { stroke: "#d83a26", width: 2.4, lift: 1, opacity });
    };
    if (given != null && given !== part) needle(given, 0.4);
    if (part != null) needle(part, 1);
  });
  return plate(
    passage(from, to),
    row(column(end(first), end(last)).height(height).style({ justify_content: "SpaceBetween" }), rail),
  );
}
