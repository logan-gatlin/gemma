import type { Pixels, Points, Vector2 } from "@gemma/core";

export type Pixel = readonly [Pixels, Pixels];
type Group = Points<{ position: Pixel }>;
export type Point = Pixel | { readonly position: Pixel };
export type Positions = Point | Group | readonly (Point | null)[];
export const many = (value: Positions | null): value is readonly (Point | null)[] => Array.isArray(value) && typeof value[0] !== "number";
export const packed = (value: Positions | null): value is Group => !!value && "position" in value && value.position instanceof Float64Array;
export const pair = ({ position }: Group, i: number): Vector2 => [position[2 * i], position[2 * i + 1]];
export const at = (point: Point) => "position" in point ? point.position : point;

export function mapped(map: (point: Vector2) => Vector2 | null, value: Positions | null) {
  const project = (p: Point | null) => p && map(at(p));
  if (packed(value)) return Array.from({ length: value.length }, (_, i) => map(pair(value, i)));
  if (!many(value)) return project(value);
  return value.map(project);
}
