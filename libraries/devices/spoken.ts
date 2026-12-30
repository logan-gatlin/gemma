import type { Kind } from "@gemma/core";
import { escapeName } from "@gemma/core/internal.ts";
import { canvas, type Pen } from "@gemma/ui";

const width = 266, height = 120, tall = 56, strip = 30;
export const bar = 18;

export const valueOf = (name: string) => `page:${escapeName(name)}` as const;

export function browser(p: Pen, x: number, y: number, w: number, h: number) {
  p.rect(x, y, w, h, { radius: 4, fill: "#2c4345", stroke: "quiet" });
  p.rect(x, y, w, bar, { radius: 4, fill: "#45595b" });
  if (w >= 32) for (const i of [0, 1, 2]) p.circle(x + 8 + 8 * i, y + bar / 2, 2.4, "quiet");
  if (w >= 72) {
    p.rect(x + 34, y + 3, w - 40, bar - 6, { radius: 5, fill: "#1b2a2c" });
    p.show("https://…", x + 41, y + 3, w - 50, bar - 6, { size: 10, align: "start", color: "quiet" });
  }
}

export function script(value: unknown, name: string, way: "in" | "out", type?: Kind) {
  const key = JSON.stringify(name), call = way === "in" ? `scene.set(${key}, …)` : `scene.get(${key})`;
  const page = way === "in" ? 9 : height - tall - 9, shown = way === "in" ? height - strip - 8 : 8, gap = way === "in" ? page + tall : shown + strip;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    browser(p, 10, page, width - 20, tall);
    p.show("<script>", 18, page + bar + 3, 80, 14, { color: "faint", font: "code", size: 11, align: "start" });
    p.show(call, 18, page + bar + 17, width - 36, 16, { color: "bright", font: "code", size: 12, align: "start" });
    p.path(`M${width / 2} ${gap + 3}v9m-4.5 -4.5l4.5 4.5l4.5 -4.5`, { stroke: "cable", width: 1.8 });
    p.show(value, 12, shown, width - 24, strip, { size: 22, color: "cable", type });
  }).ports({ [way === "in" ? "output" : "input"]: "value", at: (shown + strip / 2) / height });
}
