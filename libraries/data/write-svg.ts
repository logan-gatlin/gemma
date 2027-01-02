import type { FileWriter } from "@gemma/core/internal.ts";
import { boxOf, drawings, markup, type Drawing } from "@gemma/graphics/drawing.ts";
import type { Path } from "@gemma/graphics/knots.ts";
import { drawing as drawable } from "./drawing.ts";

const write: FileWriter<Drawing | Path | string> = (_, value) => {
  if (typeof value === "string" && /<svg[\s>]/i.test(value)) return { bytes: value };
  if (!drawable(value)) throw "Connect a drawing or a path to Data to save an SVG file.";
  const drawing = "layers" in value ? value : drawings.from([{ path: value, stroke: { paint: [0, 0, 0, 1], width: 1 } }]);
  const [left, bottom, right, top] = boxOf(drawing);
  const width = Math.max(1, Math.ceil(right - left)), height = Math.max(1, Math.ceil(top - bottom));
  const body = markup(drawing, { width, height, center: [(right + left) / 2, (top + bottom) / 2] });
  return { bytes: `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>` };
};
export default write;
