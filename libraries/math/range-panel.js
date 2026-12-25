import { gp, instruments, ui } from "@gemma/core";

const width = 104, band = 28, total = 124, span = total - band, start = band / 2;
const frame = "#30393c", paper = "#f4efdb", mark = "#47463c";

function graduations(a, b, margin, emit) {
  if (!Number.isFinite(a) || !Number.isFinite(b) || a === b) return;
  const distance = b - a;
  if (!Number.isFinite(distance)) return graduations(a / 10, b / 10, margin, emit);
  const exponent = Math.ceil(Math.log10(Math.abs(distance)) - Math.log10(span * 5 / 2));
  const unit = Math.max(Number.MIN_VALUE, 10 ** exponent), pixels = unit / distance * span;
  const phase = (a % (100 * unit)) / unit, end = phase + span / pixels, extra = margin / Math.abs(pixels);
  const first = Math.ceil(Math.min(phase, end) - extra), last = Math.floor(Math.max(phase, end) + extra);
  for (let n = first; n <= last; n++) {
    const offset = (n - phase) * pixels, multiple = [100, 50, 10, 5, 1].find(multiple => n % multiple === 0);
    const length = Math.min(34, 12 + 10 * Math.log2(Math.abs(pixels) * multiple / 4));
    const clearance = Math.min(Math.abs(offset), Math.abs(span - offset));
    const visible = length * Math.min(1, Math.max(0, (clearance - 1.5) / 2));
    if (visible > 2) emit(offset, visible);
  }
}

const rail = (context, { first, last, stops }, part, given) => instruments.face(width, total, p => {
  const { draw, line, path } = p, x = 58, at = share => start + share * span, limit = 9 / span;
  draw.rect(0, 0, width, total, { radius: 4, fill: frame });
  draw.rect(3, 3, width - 6, total - 6, { radius: 1, fill: paper });
  draw.rect(3, 3, width - 6, 7, { fill: gp.linear("#342a1640", "#342a1600") });
  const ends = [instruments.sample(context, first), instruments.sample(context, last)];
  if (stops) {
    const far = width - 3, deep = start - 3;
    for (const y of [3, at(1)]) {
      let hatch = "";
      for (let i = 6; i < far + deep; i += 6) {
        const low = Math.max(0, i - far), high = Math.min(deep, i - 3);
        hatch += `M${i - low} ${y + low}L${i - high} ${y + high}`;
      }
      draw.rect(3, y, far - 3, deep, { fill: "#4a525240" });
      path(hatch, "#30393c70", 1);
    }
  }
  for (const input of [0, 1]) line(3, at(input), stops ? width - 3 : x + 14, at(input), mark, 1.6);
  let ticks = "", margin = "";
  graduations(...ends, stops ? 0 : 9, (offset, length) => {
    const tick = `M${gp.point([x, start + offset])}h-${length.toFixed(2)}`;
    if (offset < 0 || offset > span) margin += tick;
    else ticks += tick;
  });
  if (!stops) for (let i = -1; i <= 11; i++) {
    const tick = `M${gp.point([x, at(i / 10)])}h${i % 5 ? 6 : 11}`;
    if (i < 0 || i > 10) margin += tick;
    else ticks += tick;
  }
  if (!stops) for (const share of [0, 1]) p.text(x + 27, at(share) + 5, String(share), mark, 14);
  line(x, stops ? start : 5, x, stops ? at(1) : total - 5, mark, 1.2);
  if (ticks) path(ticks, mark, 1);
  if (margin) path(margin, "#aca892", 1);
  const needle = (share, color) => {
    const y = at(Math.max(-limit, Math.min(1 + limit, share)));
    line(x - 28, y + 1.4, x + 12, y + 1.4, "#1a140a40", 2);
    line(x - 28, y, x + 12, y, color, 2);
  };
  if (Number.isFinite(given) && given !== part) needle(given, "#e9a99a");
  if (Number.isFinite(part)) needle(part, "#d83a26");
});

export function rangePanel(context, { given: input = "value", first, last, found: output = "result", stops = false }, { value, result, part, given, fault }) {
  return ui.column([
    ui.ports(ui.readout(value), { input }),
    ui.row([
      ui.column([ui.number(first), ui.number(last)], { gap: total - 2 * band }),
      ui.fixed(width, total, rail(context, { first, last, stops }, part, given)),
    ], { gap: "tight" }),
    ui.ports(ui.readout(result, fault ? { note: fault } : {}), { output }),
  ]);
}
