import type { Drawing } from "@gemma/graphics/drawing.ts";
import type { Path } from "@gemma/graphics/knots.ts";

const path = (value: unknown): value is Path => !!value && typeof value === "object" && "contours" in value
  && Array.isArray(value.contours) && value.contours.every(contour => typeof contour?.closed === "boolean" && Array.isArray(contour.knots));

export function drawing(value: unknown): value is Drawing | Path {
  if (!value || typeof value !== "object") return false;
  if (!("layers" in value)) return path(value);
  return Array.isArray(value.layers) && value.layers.every(layer => Array.isArray(layer?.path)
    ? layer.path.every((part: { path?: unknown }) => path(part?.path)) : path(layer?.path));
}
