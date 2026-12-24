import { array, number, struct, union, vector } from "@gemma/core";

const point = union(number(), array(number()));
export const placed = array(union(point, struct({ position: point }, "place")));

const spot = union(vector(2), vector(3));
export const place = union(spot, struct({ position: spot }, "place"));

export function positionOf(element) {
  const at = element?.position ?? element;
  if (typeof at === "number") return [at, 0, 0];
  if (!Array.isArray(at) || at.length > 3) return null;
  const { 0: x, 1: y = 0, 2: z = 0 } = at;
  return Number.isFinite(x) && Number.isFinite(y) && Number.isFinite(z) ? [x, y, z] : null;
}

export function positionsOf(elements) {
  const places = [];
  for (const element of elements) {
    const at = positionOf(element);
    if (!at) return null;
    places.push(at);
  }
  return places;
}

export function boundsOf(places) {
  return [0, 1, 2].map(axis => {
    let min = Infinity, max = -Infinity;
    for (const at of places) {
      min = Math.min(min, at[axis]);
      max = Math.max(max, at[axis]);
    }
    return places.length ? [min, max] : [0, 0];
  });
}
