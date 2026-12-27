import { gp } from "@gemma/core";
import { canvas, type Pen } from "@gemma/ui";

const width = 248, height = 62, room = 188, side = 16, off = "#283b3c";
const bars = [[0, 0, 16, 0], [16, 0, 16, 16], [16, 16, 16, 32], [0, 32, 16, 32], [0, 16, 0, 32], [0, 0, 0, 16], [0, 16, 16, 16]].map(([x, y, endX, endY]) => {
  const dx = endX - x, dy = endY - y, length = Math.hypot(dx, dy), r = 1.8;
  return [[0.6, 0], [r + 0.6, -r], [length - r - 0.6, -r], [length - 0.6, 0], [length - r - 0.6, r], [r + 0.6, r]].map(([u, v]) => {
    const a = x + (u * dx - v * dy) / length, b = y + (u * dy + v * dx) / length;
    return [a + (32 - b) * 0.07, b - 32];
  });
});
const glyphs: Record<string, number> = { 0: 0x3f, 1: 0x06, 2: 0x5b, 3: 0x4f, 4: 0x66, 5: 0x6d, 6: 0x7d, 7: 0x07, 8: 0x7f, 9: 0x6f };

function digits(p: Pen, token: string, color: string) {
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
    if (ch === ":") for (const y of [middle - 7, middle + 7]) p.circle(left + 3 * fit, y, 2, { fill: color });
    else if (ch === ".") p.circle(left, base - 1, 2, { fill: color });
    else bars.forEach((bar, bit) => paths[glyphs[ch] & (1 << bit) ? color : off] += gp.trail(bar.map(([u, v]) => [left + size * u, base + size * v]), true));
  }
  for (const [fill, d] of Object.entries(paths)) if (d) p.path(d, { fill });
}

function time(seconds: number) {
  const ms = Math.round(seconds * 1000), pair = (value: number) => String(Math.floor(value)).padStart(2, "0");
  return [pair(ms / 3600000), pair(ms / 60000 % 60), (ms % 60000 / 1000).toFixed(3).padStart(6, "0")].join(":");
}

export function countdown(left: number | null, ringing: boolean | null, rings = false) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (left === null) digits(p, "  :  :  .   ", off);
    else digits(p, time(left), "cable");
    const stroke = ringing ? "cable" : "quiet";
    p.path("M214 37Q217 34 217 29A6 6 0 0 1 229 29Q229 34 232 37Z", { stroke, width: 1.7, fill: ringing ? stroke : undefined });
    p.path("M223 22v1M222 40h2", { stroke, width: 2.5 });
    if (rings) p.path("M213 25Q208 29 212 34M209 22Q201 29 207 37M233 25Q238 29 234 34M237 22Q245 29 239 37", { stroke: "cable", width: 2 });
  }).ports({ output: "remaining", at: 14 / height }).ports({ output: "ringing", at: 61 / height });
}
