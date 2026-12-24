import { array, components, number, struct, union } from "@gemma/core";

const point = union(number(), array(number()));
export const placed = array(union(point, struct({ position: point })));

const sockets = 32;

export function lengthOf(shape) {
  if (typeof shape === "string") return "*";
  if (shape.union) {
    const lengths = new Set(shape.union.filter(member => member.literal !== null).map(lengthOf));
    return lengths.size === 1 ? lengths.values().next().value : "*";
  }
  const length = shape.tuple?.length ?? shape.length;
  return Number.isInteger(length) ? length : "*";
}

export function perElement(count) {
  return count > 0 && count <= sockets ? components(...Array.from({ length: count }, (_, i) => String(i)))
    : array(number(), count);
}

export function positionOf(element) {
  const at = element?.position ?? element;
  if (typeof at === "number") return [at, 0, 0];
  if (!Array.isArray(at) || !at.length || at.length > 3 || !at.every(Number.isFinite)) return null;
  return [at[0], at[1] ?? 0, at[2] ?? 0];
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
