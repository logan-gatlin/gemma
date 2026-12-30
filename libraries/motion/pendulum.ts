import { gp, type Vector2 } from "@gemma/core";
import { canvas, moved } from "@gemma/ui";
import { clamp, loose } from "@gemma/core/internal.ts";

const width = 212, height = 178, x = width / 2, pivot = 18, scale = 114, tip = scale - 10, neck = tip - 13;
const angle = (value: number) => 0.6 * (1 - 2 * value);
const at = (angle: number, radius: number, across = 0): Vector2 => [
  x - radius * Math.sin(angle) + across * Math.cos(angle),
  pivot + radius * Math.cos(angle) + across * Math.sin(angle),
];

export function pendulum(level: number | null, rate: number | null, phase: number) {
  const a = level === null ? 0 : angle(clamp(level));
  const distance = 76 - 36 * Math.min(1, Math.abs(rate ?? 0) / 2), [bx, by] = at(a, distance);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "paper");
    let marks = "";
    for (let i = 0; i <= 20; i++) marks += gp.trail([scale - (i % 5 ? 5 : 10), scale].map(r => at(angle(i / 20), r)));
    p.path(marks, { stroke: "quiet", width: 1.4 });
    for (const value of [0, 1]) p.show(String(value), ...at(angle(value) * 1.24, scale - 5), undefined, undefined, { size: 18 });
    p.show(level, width - 64, 5, 56, 24, { color: "fault", size: 16, align: "end" });
    if (level !== null) p.path(Array.from({ length: 41 }, (_, i) => {
      const value = (1 - Math.cos(2 * Math.PI * (phase - i / 28))) / 2;
      return [at(angle(value), scale)[0], pivot + scale + 6 + i * 0.9] as const;
    }), { stroke: "fault", width: 1.6 });
    p.rect(x - 32, 2, 64, 24, { fill: "steel", lift: 2 });
    for (const side of [-1, 1]) p.circle(x + side * 23, 14, 4, "screw");
    p.circle(x, pivot, 13, "steel");
    p.circle(x, pivot, 10.5, "#232a2d");
    if (level === null) return;
    p.path([at(a, 0), at(a, neck)], { stroke: "steel", width: 6 });
    p.path(gp.trail([at(a, neck, -3), at(a, neck, 3), at(a, tip)], true), { fill: "fault", lift: 3 });
    p.circle(x, pivot, 8, "brass");
    p.circle(x, pivot, 4.5, "screw");
    const opacity = loose("rate");
    if (opacity < 1) p.circle(bx, by, 7, { fill: "steel", lift: 2 });
    p.circle(bx, by, 17, { fill: "brass", lift: 3, opacity, cursor: "ns-resize", onDrag: ({ dy }) => ({ rate: dy ? moved(rate ?? 0, -dy, 1 / 18, { min: 0 }) : rate }) });
    p.circle(bx, by, 14, { fill: ["#f9d993", "#c38a40"], stroke: "#935f29", opacity });
    p.circle(bx, by, 10, { stroke: "#97662c", width: 0.8, opacity });
    p.circle(bx, by, 5.5, { fill: "screw", opacity });
  });
}
