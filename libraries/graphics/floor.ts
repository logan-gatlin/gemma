import { array, struct, union, vector, type Kind, type Vector2 } from "@gemma/core";
import { kindsOf } from "@gemma/core/internal.ts";

type Point = Vector2 | { readonly position: Vector2 };
export type Positions = Point | readonly (Point | null)[] | null;
export const position = vector(2, { unit: "px" }), point = union(position, struct({ position }));
export const many = (value: Positions): value is readonly (Point | null)[] => Array.isArray(value) && typeof value[0] !== "number";
export const at = (point: Point) => "position" in point ? point.position : point;
const numeric = (item: Kind) => item.type === "number" || typeof item.literal === "number";

export function resultOf(type?: Kind) {
  let single = false;
  const lengths = new Set<number | undefined>();
  for (const kind of kindsOf(type)) {
    if (kind.type === "array") {
      const items = kindsOf(kind.items);
      const pair = kind.length === 2 || kind.length === undefined;
      if (pair && items.some(item => item.type === "any" || numeric(item))) single = true;
      if (!pair || !items.length || items.some(item => !numeric(item))) lengths.add(kind.length);
    } else if (kind.type === "points") lengths.add(kind.length);
    else {
      single = true;
      if (kind.type === "any") lengths.add(undefined);
    }
  }
  if (!lengths.size) return position;
  const list = array(position, lengths.size === 1 ? [...lengths][0] : undefined);
  return single ? union(position, list) : list;
}

export function mapped(map: (point: Vector2) => Vector2 | null, value: Positions, type?: Kind) {
  const project = (p: Point | null) => p && map(at(p));
  if (!many(value)) return project(value);
  if (value[0] == null && resultOf(type).type === "vector") return null;
  return value.map(project);
}
