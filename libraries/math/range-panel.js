import { gp, instruments, ui } from "@gemma/core";

const width = 212, field = 112, band = 44, caption = 36, total = 2 * band + caption, span = total - band, start = band / 2;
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

const reading = (value, fault) => fault
  ? instruments.screen(36, p => p.text(width - 12, 23, fault, instruments.low, 14, "end", width - 24), width)
  : value?.sound ? instruments.screen(36, p => p.value(value, { x: 12, y: 18, width: width - 24, height: 22 }), width)
  : instruments.readout(value, { width, height: 36, inset: 12, size: 19, digits: 10 });

function backing({ draw, width, height }, top, bottom, right = false) {
  const left = right ? 0 : 3, y = top ? 3 : 0, w = width - 3;
  draw.rect(0, 0, width, height, { fill: frame });
  draw.rect(left, y, w, height - y - (bottom ? 3 : 0), { fill: paper });
  if (top) draw.rect(left, 3, w, 7, { fill: gp.linear("#342a1640", "#342a1600") });
  if (bottom) draw.rect(left, height - 4, w, 1, { fill: "#fffdf7" });
}

function endpoint(context, key, top) {
  const paint = (p, { value, connected, entry, text }) => {
    backing(p, top, !top);
    const y = band / 2;
    p.draw.rect(10, y - 13, field - 16, 26, {
      radius: 3, fill: connected ? "#d2dad3" : "#fffdf2", stroke: entry ? "#b74928" : "#bcb69f",
    });
    if (value?.sound) return p.value(value, { x: 20, y, width: field - 36, height: 20, color: "#126056" });
    p.number(value, { token: text, entry, entryDigits: 12, align: "center", width: field - 26, x: 15, y,
      size: 16, slots: 1, color: connected ? "#126056" : instruments.ink });
  };
  return ui.ports(instruments.numberFace(context, key, { width: field, height: band, inlineEntry: true }, paint), { input: key });
}

const rail = (context, { first, last, stops }, part, given) => instruments.face(width - field, total, p => {
  const { draw, line, path } = p, x = 56, at = share => start + share * span, limit = 14 / span;
  backing(p, true, true, true);
  const ends = [instruments.sample(context, first), instruments.sample(context, last)];
  if (stops) {
    const far = p.width - 3, deep = start - 3;
    for (const y of [3, at(1)]) {
      let hatch = "";
      for (let i = 0; i < far + deep; i += 6) {
        const low = Math.max(0, i - far), high = Math.min(deep, i);
        hatch += `M${i - low} ${y + low}L${i - high} ${y + high}`;
      }
      draw.rect(0, y, far, deep, { fill: "#4a525240" });
      path(hatch, "#30393c70", 1);
    }
  }
  for (const input of [0, 1]) line(stops ? 0 : 2, at(input), stops ? p.width - 3 : x + 14, at(input), mark, 1.6);
  let ticks = "", margin = "";
  graduations(...ends, stops ? 0 : 12, (offset, length) => {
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
  line(x, stops ? start : 10, x, stops ? at(1) : total - 10, mark, 1.2);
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

export function rangePanel(context, { first, last, stops = false }, { value, result, part, given, fault }) {
  const fields = [
    endpoint(context, first, true),
    ui.fixed(field, caption, instruments.face(field, caption, p => backing(p, false, false))),
    endpoint(context, last, false),
  ];
  return ui.column([
    ui.ports(reading(value), { input: "value" }),
    ui.row([ui.column(fields, { gap: "joined" }), ui.fixed(width - field, total, rail(context, { first, last, stops }, part, given))], { gap: "joined" }),
    ui.ports(reading(result, fault), { output: "value" }),
  ], { gap: 8 });
}
