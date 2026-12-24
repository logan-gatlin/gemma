import { gp, instruments, ui } from "@gemma/core";

const width = 212, height = 178, x = width / 2, pivot = 18, scale = 114, tip = scale - 10, neck = tip - 13;
const angle = value => 0.6 * (1 - 2 * value);
const at = (angle, radius, across = 0) => [
  x - radius * Math.sin(angle) + across * Math.cos(angle),
  pivot + radius * Math.cos(angle) + across * Math.sin(angle),
];

function paper(p, phase) {
  p.opening(0, 0, width, height);
  p.draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: gp.linear("#e9e4cf", "#f7f3e4") });
  let marks = "";
  for (let i = 0; i <= 20; i++) marks += gp.trail([scale - (i % 5 ? 5 : 10), scale].map(r => at(angle(i / 20), r)));
  p.path(marks, "#59584f", 1.4);
  if (Number.isFinite(phase)) p.path(gp.trail(Array.from({ length: 41 }, (_, i) => {
    const value = (1 - Math.cos(2 * Math.PI * (phase - i / 28))) / 2;
    return [at(angle(value), scale)[0], pivot + scale + 6 + i * 0.95];
  })), "#c62d18", 1.6);
  for (const value of [0, 1]) {
    const [left, base] = at(angle(value) * 1.24, scale - 5);
    p.text(left, base + 6, String(value), instruments.ink, 18);
  }
  p.lip(0, 0, width, height);
}

function bracket(p) {
  p.draw.rect(x - 32, 2, 64, 24, { radius: 4, fill: "#39454a", shadow: p.cast(2) });
  p.draw.rect(x - 31, 3, 62, 22, { radius: 3, fill: gp.linear("#fcfdf8", "#929fa3") });
  for (const side of [-1, 1]) p.screw(x + side * 23, 14, 4);
  p.disc(x, pivot, 13, "steel");
  p.draw.circle(x, pivot, 10.5, { fill: "#232a2d" });
}

export function pendulum(level, rate, phase) {
  const a = Number.isFinite(level) ? angle(Math.max(0, Math.min(1, level))) : 0;
  const distance = 76 - 36 * (Number.isFinite(rate) ? Math.min(1, Math.abs(rate) / 2) : 0), [bx, by] = at(a, distance);
  const pointer = drop => gp.trail([[neck, -3], [neck, 3], [tip, 0]].map(([r, side]) => {
    const [px, py] = at(a, r, side);
    return [px, py + drop];
  }), true);
  return ui.fixed(width, height, instruments.face(width, height, p => {
    const { draw, line } = p, [sx, sy] = at(a, neck - 2), shade = "#0b10132c";
    paper(p, phase);
    bracket(p);
    line(x, pivot + 4, sx, sy + 4, shade, 6);
    draw.path(pointer(4), { fill: shade });
    draw.circle(bx, by + 4, 17, { fill: shade });
    for (const [offset, thickness, color] of [[0, 6, "#39454a"], [0, 5, "#aab4b7"], [-1.3, 1.6, "#f6faf7"]])
      line(...at(a, 0, offset), ...at(a, neck - 2, offset), color, thickness);
    draw.path(pointer(0), { fill: "#c62d18" });
    p.disc(x, pivot, 8, "brass");
    p.screw(x, pivot, 4.5);

    p.disc(bx, by, 17, "brass", { shadow: false });
    draw.circle(bx, by, 14, { fill: gp.linear("#f9d993", "#c38a40"), stroke: "#935f29", strokeWidth: 0.9 });
    draw.circle(bx, by, 10.5, { stroke: "#97662c", strokeWidth: 0.8 });
    draw.circle(bx, by, 9.6, { stroke: "#fce3a2", strokeWidth: 0.8 });
    p.disc(bx, by, 5.5, "steel", { shadow: false });
    line(...at(a, distance, -3.5), ...at(a, distance, 3.5), "#374348", 1.6);
  }));
}
