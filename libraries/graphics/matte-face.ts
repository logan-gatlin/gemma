import type { Picture } from "@gemma/core";
import { busy, clamp, plugged, typeOf } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, plate, row, screen } from "@gemma/ui";
import { handle } from "./board.ts";
import { widest } from "./matte.ts";
import { work, type Working } from "./model-card.ts";
import type { Models } from "./matte-sources.ts";

const about = { what: "BiRefNet + ViTMatte", by: "ZhengPeng7 and HUST-VL", licence: "MIT and Apache 2.0" };
const small = { width: 92, height: 68 }, large = { width: 222, height: 150 };

const band = (edge: number | undefined) => canvas(138, 58, p => {
  p.rect(0, 0, 138, 58, "glass");
  p.rect(6, 6, 63, 46, "quiet");
  if (edge === undefined) return;
  const radius = 54 * clamp(edge / widest), color = typeOf("edgeWidth") ? "cable" : "hand";
  if (radius) {
    p.rect(69 - radius, 6, 2 * radius, 46, { fill: color, opacity: 0.28 });
    p.rect(69, 6, radius, 46, {}, () => {
      for (let i = 0; i < 8; i++) p.path(`M69 ${10 + 5.5 * i}q26 ${i % 2 ? 6 : -6} ${54 - i * 13 % 30} 0`, { stroke: "quiet", width: 1.5 });
    });
    p.rect(68 - radius, 6, 2, 46, color);
  }
  p.rect(68 + radius, 6, 2, 46, color);
  handle(p, [69 + radius, 29], { port: "edgeWidth", r: 8, hitRadius: 14, dot: "hand", cursor: "ew-resize",
    onDrag: ({ dx }) => ({ edgeWidth: moved(edge, dx, widest / 54, { min: 0, max: widest }) }) });
});

export function face({ image, mask, edgeWidth }: { image?: Picture; mask?: Picture; edgeWidth?: number }, last: Working & { image?: Picture | null; mask?: Picture | null }, models: Models) {
  const ready = image && edgeWidth !== undefined && (mask || !plugged("mask"));
  const result = ready && (!last.image || busy()) ? work(large.width, large.height, about, models.needed(!!mask, edgeWidth).missing(), last) : screen(last.image, large);
  return plate(
    row(column(screen(image, small).ports({ input: "image" }), screen(mask, small).ports({ input: "mask" })), result.ports({ output: "image" })),
    row(band(edgeWidth), field("edgeWidth").size(77, 42).fontSize(17), screen(last.mask, { ...small, height: 58 }).ports({ output: "mask" })),
  );
}
