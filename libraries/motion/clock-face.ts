import { gp, instruments, ui, type Tools, type Vector2 } from "@gemma/core";

const width = 212, x = width / 2, r = 96, y = r + 3, rim = r - 12, top = y + r + 11, room = 48, height = top + room;
const faint = "#827f70";

const at = (turn: number, radius: number, across = 0, drop = 0): Vector2 => {
  const a = turn * 2 * Math.PI, sin = Math.sin(a), cos = Math.cos(a);
  return [x + radius * sin + across * cos, y - radius * cos + across * sin + drop];
};

function elapsed(p: Tools, seconds: number) {
  const whole = Math.floor(seconds), middle = top + room / 2, parts: { digits: string; unit: string; width: number }[] = [];
  const add = (value: number, unit: string) => parts.push({ digits: String(value).padStart(2, "0"), unit, width: unit === "m" ? 17 : 12 });
  if (whole >= 86400) add(Math.floor(whole / 86400), "d");
  if (whole >= 3600) add(Math.floor(whole / 3600) % 24, "h");
  if (whole >= 60) add(Math.floor(whole / 60) % 60, "m");
  add(whole % 60, "s");

  const gap = parts.length === 4 ? 8 : 12, cells = parts.reduce((n, { digits }) => n + digits.length, 0);
  const spacing = parts.reduce((n, { width }) => n + width, (parts.length - 1) * gap);
  const pitch = Math.min(28 * 0.59, (width - 24 - spacing) / cells), size = pitch / 0.59, base = middle + size * 0.35;
  let left = (width - spacing - cells * pitch) / 2;
  for (const { digits, unit, width } of parts) {
    left += digits.length * pitch;
    p.text(digits, left, base, instruments.mint, size, "end");
    p.text(unit, left + 3, base, instruments.low, 14, "start");
    left += width + gap;
  }
}

const face = (seconds: number) => instruments.face(width, height, p => {
  const { draw, path } = p, { linear } = gp, { ink, travel } = instruments;
  draw.circle(x, y, r, { fill: "#39454a", shadow: p.cast(1.6) });
  draw.circle(x, y, r - 0.8, { fill: linear("#fdfefb", "#7c888c") });
  draw.circle(x, y, r - 4.6, { fill: linear("#5a666a", "#eef2f0") });
  draw.circle(x, y, r - 5.6, { fill: linear("#8f8a75", "#f7f3e4") });
  draw.circle(x, y + 1, r - 6.6, { fill: linear("#ebe6d2", "#f9f6ea") });
  let fine = "", bold = "";
  for (let i = 0; i < 60; i++) {
    const mark = (length: number) => gp.trail([at(i / 60, rim - length), at(i / 60, rim)]);
    if (i % 5) fine += mark(5);
    else bold += mark(10);
  }
  path(fine, faint, 1.2);
  path(bold, ink, 2.8);
  const print = (radius: number, size: number, count: number, color: string) => {
    for (let i = 1; i <= 12; i++) {
      const [left, base] = at(i / 12, radius);
      p.text(String(i * count), left, base + size * 0.35, color, size);
    }
  };
  print(63, 13, 5, ink);
  const minutes = travel("minutes", seconds >= 60 ? 1 : 0), hours = travel("hours", seconds >= 3600 ? 1 : 0);
  if (hours > 0) print(38, 10, 1, gp.fade(faint, hours));
  const hand = (period: number, tip: number, tail: number, root: number, end: number, color: string, lift: number) => {
    const turn = seconds % period / period;
    const blade = (drop: number) => gp.trail([[-tail, -root], [tip, -end], [tip, end], [-tail, root]]
      .map(([radius, across]) => at(turn, radius, across, drop)), true);
    draw.path(blade(lift), { fill: "#0b101338" });
    draw.path(blade(0), { fill: color });
  };
  if (hours > 0) hand(43200, 28 * hours, 3, 4, 2.8, ink, 1.4);
  if (minutes > 0) hand(3600, (rim - 26) * minutes, 3, 3, 1.6, ink, 1.9);
  hand(60, rim - 2, 17, 1.6, 0.8, "#d3260f", 2.4);
  p.disc(x, y, 6, "brass");
  p.well(0, top, width, room);
  elapsed(p, seconds);
});

export const clockFace = (seconds: number) => instruments.mount(ui.fixed(width, height, face(seconds)), {}, { elapsed: top + room / 2 });
