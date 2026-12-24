import { measure, segments, still, tangentAt } from "./knots.js";

const { abs, floor, max, min } = Math;

const rulers = new WeakMap();
function rulerOf(contour) {
  if (!Object.isFrozen(contour)) return measure(contour);
  if (!rulers.has(contour)) rulers.set(contour, measure(contour));
  return rulers.get(contour);
}

export function tape({ contours }) {
  let length = 0;
  const parts = contours.map(contour => {
    const ruler = rulerOf(contour), from = length;
    length += ruler.length;
    return { contour, ruler, from, to: length };
  });
  const lines = parts.filter(part => part.to > part.from), rounding = 1e-12 * length;
  const ring = parts.length === 1 && contours[0].closed && length > 0;

  function place(distance) {
    if (!ring) return max(0, min(length, distance));
    return distance && (distance - length * floor(distance / length) || length);
  }

  return {
    length, ring,
    at(distance) {
      const on = place(distance), part = lines.find(part => on <= part.to) ?? lines.at(-1);
      if (!part) {
        const dot = contours.find(({ knots }) => knots.length)?.knots[0];
        return dot ? { position: [dot[0], dot[1]], tangent: null, normal: null, distance: 0 } : null;
      }
      const { contour, ruler } = part, { position, tangent } = ruler.at(on - part.from);
      const [x, y] = contour.closed && on >= part.to - rounding
        ? tangentAt(segments(contour).findLast(side => !still(side)), 1) : tangent;
      return { position, tangent: [x + 0, y + 0], normal: [0 - y, x + 0], distance: on };
    },
    slice(from, to) {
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

export function trim(path, { start = 0, end = 1, offset = 0, together = false } = {}) {
  if (together) {
    const each = path.contours.map(contour => trim({ contours: [contour] }, { start, end, offset }));
    return each.includes(null) ? null : { contours: each.flatMap(({ contours }) => contours) };
  }
  const { length, ring, slice } = tape(path);
  if (!Number.isFinite(length)) return null;
  let from = min(start, end) + offset, to = max(start, end) + offset;
  if (ring ? abs(end - start) >= 1 : from <= 0 && to >= 1 && to > from) return path;
  if (!ring) from = max(0, from), to = min(1, to);
  return to > from ? slice(from * length, to * length) : { contours: [] };
}
