import { gp, instruments } from "@gemma/core";

const width = 248, height = 90, room = 220, side = 18;
export const status = 20 / height, counting = status + instruments.jack / height;

const bars = [
  [0, 0, 16, 0], [16, 0, 16, 16], [16, 16, 16, 32], [0, 32, 16, 32],
  [0, 16, 0, 32], [0, 0, 0, 16], [0, 16, 16, 16],
  [8, 2, 8, 14], [8, 18, 8, 30], [2.4, 2, 7.4, 14], [13.6, 2, 8.6, 14],
].map(([x, y, endX, endY], index) => {
  const dx = endX - x, dy = endY - y, length = Math.hypot(dx, dy), r = index < 7 ? 1.8 : 1.35;
  return [[0.6, 0], [r + 0.6, -r], [length - r - 0.6, -r], [length - 0.6, 0], [length - r - 0.6, r], [r + 0.6, r]].map(([u, v]) => {
    const a = x + (u * dx - v * dy) / length, b = y + (u * dy + v * dx) / length;
    return [a + (32 - b) * 0.07, b - 32];
  });
});
const glyphs = {
  0: 0x3f, 1: 0x06, 2: 0x5b, 3: 0x4f, 4: 0x66, 5: 0x6d, 6: 0x7d, 7: 0x07, 8: 0x7f, 9: 0x6f,
  s: 0x6d, m: 0x636, i: 0x189, n: 0x54, h: 0x74, d: 0x5e, e: 0x79, "-": 0x40, "+": 0x1c0,
};

function digits(p, token, color, center, entry) {
  const clock = token.includes(":"), window = entry?.window(20, false);
  const typed = window?.glyphs ?? Array.from(token.slice(-20), ch => ({ ch })), negative = clock && /^-\d/.test(token) && typed[0]?.ch === "-";
  if (negative) p.line(8, center, 13, center, color, 2.5);
  const cells = [];
  let wide = 0, fraction = false, digit = false;
  for (const glyph of typed.slice(negative ? 1 : 0)) {
    const ch = glyph.ch.toLowerCase(), unit = /[sminhd]/.test(ch), scale = unit ? 0.7 : fraction ? 0.6 : 1;
    if (unit && digit) wide += 6;
    cells.push({ ch, x: wide, scale, index: glyph.index });
    wide += ch === ":" ? 11 : ch === "." || ch === " " ? 8 : Math.ceil(24 * scale);
    digit = /[0-9]/.test(ch);
    if (clock && ch === ".") fraction = true;
  }
  const fit = Math.min(1, room / Math.max(1, wide)), base = center + 16, paths = ["", "", ""];
  for (const { ch, x, scale } of cells) {
    const left = side + fit * x;
    if (ch === " ") continue;
    if (ch === ":") for (const y of [center - 8, center + 8]) p.draw.circle(left + 3 * fit, y, 2.2, { fill: color });
    else if (ch === ".") p.draw.circle(left, base, 2, { fill: color });
    else bars.forEach((bar, bit) => {
      const layer = (glyphs[ch] ?? 0x53) & (1 << bit) ? 2 : bit < 7 ? 1 : 0;
      paths[layer] += gp.trail(bar.map(([u, v]) => [left + fit * scale * u, base + scale * v]), true);
    });
  }
  const inks = ["#203032", "#283b3c", color];
  paths.forEach((d, i) => { if (d) p.draw.path(d, { fill: inks[i] }); });
  if (!entry) return;
  const stops = [...(negative ? [[0, 8]] : []), ...cells.map(({ index, x }) => [index, side + fit * x]), [window.end, side + fit * wide]];
  const [from, to] = entry.mark(stops), left = from === to ? Math.min(width - 20, from) : from;
  p.line(left, base + 6, from === to ? left + 10 : Math.max(left + 2, to - 4), base + 6, color, 2);
}

function bell(p, active) {
  const { mint, low, dim } = instruments, color = active ? mint : active == null ? dim : low;
  p.path("M214 25Q217 22 217 17A6 6 0 0 1 229 17Q229 22 232 25Z", color, 1.7, active ? color : undefined);
  p.line(223, 10, 223, 11, color, 2.6);
  p.line(222, 28, 224, 28, color, 2.4);
  if (active) p.path("M213 13Q208 17 212 22M209 10Q201 17 207 25M233 13Q238 17 234 22M237 10Q245 17 239 25", mint, 2);
}

export function alarmFace(context) {
  const remaining = context.output("remaining"), countdown = remaining == null ? null : instruments.formatNumber("clock", remaining);
  const left = countdown && countdown.text + countdown.unit;
  const setting = { width, height, header: 30, format: "clock", inlineEntry: true, min: 0 };
  return instruments.numberFace(context, "duration", setting, (p, { value, text, unit, color, center, entry }) => {
    const { low } = instruments, whole = value == null ? "--:--:--.---" : text + unit;
    p.well(0, 0, width, height);
    if (left && !entry) {
      p.text(16, 25, "TIME LEFT", color, 13, "start");
      p.text(92, 25, "of " + whole, low, 13, "start", 114);
    } else {
      p.text(16, 25, "ALARM", low, 13, "start");
      p.line(73, 20, 198, 20, "#395152");
    }
    bell(p, context.output("value"));
    digits(p, entry?.text ?? left ?? whole, color, center, entry);
  });
}
