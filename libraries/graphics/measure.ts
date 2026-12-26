import type { Vector2 } from "@gemma/core";
import { once } from "./drawing.ts";
import { ruler, segments, still, tangentAt, type Path } from "./knots.ts";

const { abs, floor, max, min } = Math;

const rulerOf = once(ruler);

export function measure({ contours }: Path) {
  let length = 0;
  const parts = contours.map(contour => {
    const ruler = rulerOf(contour), from = length;
    length += ruler.length;
    return { contour, ruler, from, to: length };
  });
  const lines = parts.filter(part => part.to > part.from), rounding = 1e-12 * length;
  const ring = parts.length === 1 && contours[0].closed && length > 0;

  function place(distance: number): number {
    if (!ring) return max(0, min(length, distance));
    return distance && (distance - length * floor(distance / length) || length);
  }

  return {
    length, ring,
    at(distance: number): { position: Vector2; tangent: Vector2 | null; normal: Vector2 | null; distance: number } | null {
      const on = place(distance), part = lines.find(part => on <= part.to) ?? lines.at(-1);
      const spot = part?.ruler.at(on - part.from);
      if (!part || !spot) {
        const dot = contours.find(({ knots }) => knots.length)?.knots[0];
        return dot ? { position: [dot[0], dot[1]], tangent: null, normal: null, distance: 0 } : null;
      }
      const { contour } = part, { position, tangent } = spot;
      const [x, y] = contour.closed && on >= part.to - rounding
        ? tangentAt(segments(contour).filter(side => !still(side)).slice(-1)[0], 1) : tangent;
      return { position, tangent: [x + 0, y + 0], normal: [0 - y, x + 0], distance: on };
    },
    slice(from: number, to: number): Path {
      if (ring) {
        if (to - from >= length - rounding) return { contours };
        return { contours: to - from > rounding ? [parts[0].ruler.slice(from, to)] : [] };
      }
      return {
        contours: parts.flatMap(({ contour, ruler, ...part }) => {
          const a = max(from, part.from), b = min(to, part.to);
          if (part.to === part.from) return from <= part.from && part.from <= to ? [contour] : [];
          if (a <= part.from + rounding && b >= part.to - rounding) return [contour];
          return b - a > rounding ? [ruler.slice(a - part.from, b - part.from)] : [];
        }),
      };
    },
  };
}

export function trim(path: Path, { start = 0, end = 1, offset = 0, together = false }: { readonly start?: number; readonly end?: number; readonly offset?: number; readonly together?: boolean } = {}): Path {
  if (together) {
    return { contours: path.contours.flatMap(contour => trim({ contours: [contour] }, { start, end, offset }).contours) };
  }
  const { length, ring, slice } = measure(path);
  if (!Number.isFinite(length)) throw "The path is too large";
  let from = min(start, end) + offset, to = max(start, end) + offset;
  if (ring ? abs(end - start) >= 1 : from <= 0 && to >= 1 && to > from) return path;
  if (!ring) from = max(0, from), to = min(1, to);
  return to > from ? slice(from * length, to * length) : { contours: [] };
}
