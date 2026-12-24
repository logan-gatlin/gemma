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

function reading(value, fault) {
  const height = 36;
  return ui.fixed(width, height, instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (fault) p.text(width - 12, height / 2 + 5, fault, instruments.low, 14, "end", width - 24);
    else p.number(value, { x: 12, width: width - 24, size: 19, digits: 10 });
  }));
}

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
    p.number(value, { token: text, entry, entryDigits: 12, align: "center", width: field - 26, x: 15, y,
      size: 16, slots: 1, color: connected ? "#126056" : instruments.ink });
  };
  return ui.ports(instruments.numberFace(context, key, { width: field, height: band, inlineEntry: true }, paint), { input: key });
}

const rail = (context, { first, last, arrows }, part) => instruments.face(width - field, total, p => {
  const { draw, line, path } = p, { linear } = gp, x = p.width - (arrows ? 44 : 26), edge = x - 17, half = 7;
  backing(p, true, true, true);
  for (const input of [0, 1]) {
    const y = start + input * span;
    line(2, y, edge, y, mark, 1.6);
    if (arrows) {
      path(`M${x + 19 - 3 * arrows} ${y}l${6 * arrows} -3.5v7Z`, mark, 0.5, mark);
      p.text(x + 32, y + 5, String(input), mark, 14);
    }
  }
  let ticks = "", margin = "";
  graduations(instruments.sample(context, first), instruments.sample(context, last), arrows ? 12 : 0, (offset, length) => {
    const tick = `M${gp.point([edge, start + offset])}h-${length.toFixed(2)}`;
    if (offset < 0 || offset > span) margin += tick;
    else ticks += tick;
  });
  if (ticks) path(ticks, mark, 1);
  if (margin) path(margin, "#aca892", 1);
  p.opening(x - 14, 4, 28, total - 8);
  p.rod(x, 9, x, total - 9, 5, "steel", { shadow: false });
  if (!arrows) for (const side of [-1, 1]) {
    const y = total / 2 + side * (span / 2 + half + 5);
    draw.rect(x - 12, y - 5, 24, 10, { radius: 2, fill: linear("#fffef7", "#909da1") });
    p.screw(x, y, 3.5);
  }
  if (!Number.isFinite(part)) return;
  const y = start + Math.max(-12, Math.min(span + 12, part * span));
  draw.rect(x - 12, y - half, 24, 2 * half, { radius: 2, fill: linear("#526265", "#111c20"), stroke: "#101a1c" });
  line(x - 11, y, x + 11, y, "#ff5138", 2);
  path(`M${x - 12} ${y - 5}v10L${edge - 9} ${y}Z`, "#a42318", 0.6, "#ed432c");
});

export function rangePanel(context, { first, last, arrows = 0 }, { value, result, part, fault }) {
  const fields = [
    endpoint(context, first, true),
    ui.fixed(field, caption, instruments.face(field, caption, p => backing(p, false, false))),
    endpoint(context, last, false),
  ];
  return ui.column([
    ui.ports(reading(value), { input: "value" }),
    ui.row([ui.column(fields, { gap: "joined" }), ui.fixed(width - field, total, rail(context, { first, last, arrows }, part))], { gap: "joined" }),
    ui.ports(reading(result, fault), { output: "value" }),
  ], { gap: 8 });
}
