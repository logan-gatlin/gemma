import { escapeName } from "@gemma/core/internal.ts";
import { canvas } from "@gemma/ui";

const width = 266, height = 86;

export const valueOf = (name: string) => `page:${escapeName(name)}` as const;

export function script(value: unknown, name: string, way: "in" | "out") {
  const key = JSON.stringify(name), call = way === "in" ? `scene.set(${key}, …)` : `scene.get(${key})`;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.show(typeof value === "string" ? value.replace(/^<svg/, "\u200b<svg") : value, 12, 9, width - 24, 38, { size: 22, color: "cable" });
    p.path(`M12 55H${width - 12}`, { stroke: "faint" });
    p.show(call, 10, 56, width - 20, 26, { color: "quiet", font: "code", size: 12 });
  }).ports(way === "in" ? { output: "value", at: 28 / height } : { input: "value", at: 28 / height });
}
