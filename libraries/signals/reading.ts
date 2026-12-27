import type { Pen } from "@gemma/ui";

export function reading(p: Pen, value: unknown, x: number, y: number, w: number, h: number, size: number, color?: string) {
  const text = typeof value === "string" ? value.replace(/^<svg/, "\u200b<svg") || "“”" : value;
  if (typeof text === "string") size = Math.max(11, Math.min(size, w * 1.8 / text.length));
  p.show(text, x, y - h / 2, w, h, { size, color, align: "end" });
}
