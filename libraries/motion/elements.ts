import { struct, union, vector, type Numbers, type Vector3 } from "@gemma/core";
import { rangeOf } from "@gemma/core/internal.ts";

const spot = union(vector(2), vector(3));
export const place = union(spot, struct({ position: spot }, "place"));

export function positionOf(element: unknown): Vector3 | null {
  const at = (element as { readonly position?: unknown } | null | undefined)?.position ?? element;
  if (typeof at === "number") return [at, 0, 0];
  if (!Array.isArray(at) || at.length > 3) return null;
  const { 0: x, 1: y = 0, 2: z = 0 }: Numbers = at;
  return Number.isFinite(x) && Number.isFinite(y) && Number.isFinite(z) ? [x, y, z] : null;
}

export function positionsOf(elements: Iterable<unknown>): Vector3[] | null {
  const places = [];
  for (const element of elements) {
    const at = positionOf(element);
    if (!at) return null;
    places.push(at);
  }
  return places;
}

export const boundsOf = (places: readonly Numbers[]) => [0, 1, 2].map(axis => places.length ? rangeOf(places.map(at => at[axis])) : [0, 0]);
