import { gp, instruments, type Tools } from "@gemma/core";

const width = 248, height = 62, room = 188, side = 16, off = "#283b3c";
const bars = [[0, 0, 16, 0], [16, 0, 16, 16], [16, 16, 16, 32], [0, 32, 16, 32], [0, 16, 0, 32], [0, 0, 0, 16], [0, 16, 16, 16]].map(([x, y, endX, endY]) => {
  const dx = endX - x, dy = endY - y, length = Math.hypot(dx, dy), r = 1.8;
  return [[0.6, 0], [r + 0.6, -r], [length - r - 0.6, -r], [length - 0.6, 0], [length - r - 0.6, r], [r + 0.6, r]].map(([u, v]) => {
    const a = x + (u * dx - v * dy) / length, b = y + (u * dy + v * dx) / length;
    return [a + (32 - b) * 0.07, b - 32];
  });
});
const glyphs: Record<string, number> = { 0: 0x3f, 1: 0x06, 2: 0x5b, 3: 0x4f, 4: 0x66, 5: 0x6d, 6: 0x7d, 7: 0x07, 8: 0x7f, 9: 0x6f };

function digits(p: Tools, token: string, color: string) {
  const cells: { ch: string; x: number; scale: number }[] = [], paths = { [off]: "", [color]: "" };
  let wide = 0, fraction = false;
  for (const ch of token) {
    const scale = fraction ? 0.6 : 1;
    cells.push({ ch, x: wide, scale });
    wide += ch === ":" ? 11 : ch === "." ? 8 : 24 * scale;
    fraction ||= ch === ".";
  }
  const fit = Math.min(1, room / wide), middle = height / 2, base = middle + 16 * fit;
  for (const { ch, x, scale } of cells) {
    const left = side + fit * x, size = fit * scale;
    if (ch === ":") for (const y of [middle - 7, middle + 7]) p.draw.circle(left + 3 * fit, y, 2, { fill: color });
    else if (ch === ".") p.draw.circle(left, base - 1, 2, { fill: color });
    else bars.forEach((bar, bit) => paths[glyphs[ch] & (1 << bit) ? color : off] += gp.trail(bar.map(([u, v]) => [left + size * u, base + size * v]), true));
  }
  for (const [fill, d] of Object.entries(paths)) if (d) p.draw.path(d, { fill });
}

function bell(p: Tools, active: boolean) {
  const { mint, dim } = instruments, color = active ? mint : dim;
  p.path("M214 37Q217 34 217 29A6 6 0 0 1 229 29Q229 34 232 37Z", color, 1.7, active ? color : undefined);
  p.line(223, 22, 223, 23, color, 2.6);
  p.line(222, 40, 224, 40, color, 2.4);
  if (active) p.path("M213 25Q208 29 212 34M209 22Q201 29 207 37M233 25Q238 29 234 34M237 22Q245 29 239 37", mint, 2);
}

export function countdown({ outputs, report }: { readonly outputs: { readonly remaining: number | null }; readonly report: boolean | null }) {
  const left = outputs.remaining;
  return instruments.screen(height, p => {
    if (left === null) digits(p, "  :  :  .   ", off);
    else digits(p, instruments.clockText(left, 3, true), instruments.mint);
    bell(p, report === true);
  }, width);
}
