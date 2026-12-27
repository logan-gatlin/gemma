import { gp, type Vector2 } from "@gemma/core";
import { asClock } from "@gemma/core/internal.ts";
import { canvas, travel } from "@gemma/ui";

const width = 212, x = width / 2, r = 96, y = r + 3, rim = r - 12, top = y + r + 11, room = 48, height = top + room;
const faint = "#827f70";

const at = (turn: number, radius: number, across = 0): Vector2 => {
  const a = turn * 2 * Math.PI, sin = Math.sin(a), cos = Math.cos(a);
  return [x + radius * sin + across * cos, y - radius * cos + across * sin];
};

export const clockFace = (seconds: number | null) => canvas(width, height, p => {
  p.circle(x, y, r, { fill: "steel", lift: 1.6 });
  p.circle(x, y, r - 4.6, ["#5a666a", "#eef2f0"]);
  p.circle(x, y, r - 5.6, ["#8f8a75", "#f7f3e4"]);
  p.circle(x, y + 1, r - 6.6, ["#ebe6d2", "#f9f6ea"]);
  let fine = "", bold = "";
  for (let i = 0; i < 60; i++) {
    const mark = (length: number) => gp.trail([at(i / 60, rim - length), at(i / 60, rim)]);
    if (i % 5) fine += mark(5);
    else bold += mark(10);
  }
  p.path(fine, { stroke: faint, width: 1.2 });
  p.path(bold, { stroke: "bright", width: 2.8 });
  const print = (radius: number, size: number, count: number, color: string) => {
    for (let i = 1; i <= 12; i++) p.show(String(i * count), ...at(i / 12, radius), undefined, undefined, { size, color });
  };
  print(63, 13, 5, "bright");
  p.rect(0, top, width, room, "glass");
  if (seconds === null) return void p.show(null, 0, top, width, room);
  const minutes = travel("minutes", seconds >= 60 ? 1 : 0), hours = travel("hours", seconds >= 3600 ? 1 : 0);
  if (hours > 0) print(38, 10, 1, gp.fade(faint, hours));
  const hand = (period: number, tip: number, tail: number, root: number, end: number, fill: string, lift: number) => {
    const turn = seconds % period / period;
    p.path(gp.trail([[-tail, -root], [tip, -end], [tip, end], [-tail, root]]
      .map(([radius, across]) => at(turn, radius, across)), true), { fill, lift });
  };
  if (hours > 0) hand(43200, 28 * hours, 3, 4, 2.8, "bright", 1.4);
  if (minutes > 0) hand(3600, (rim - 26) * minutes, 3, 3, 1.6, "bright", 1.9);
  hand(60, rim - 2, 17, 1.6, 0.8, "#d3260f", 2.4);
  p.circle(x, y, 6, { fill: "brass", lift: 2 });
  p.show(seconds, 0, top, width, room, asClock({ size: 30, color: "cable" }));
}).ports({ output: "elapsed", at: (top + room / 2) / height });
