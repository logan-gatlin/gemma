import { transforms, union, type Kind, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";

export function depths(shape: Kind): (2 | 3)[] {
  if (shape.union) return [...new Set(shape.union.flatMap(depths))];
  return shape.fields ? [shape.fields.z ? 3 : 2] : [];
}
export const spread = <T>(all: readonly (2 | 3)[], shape: (dimensions: 2 | 3) => Kind<T>) => all.length > 1 ? union(...all.map(shape)) : shape(all[0]);

export const finite = (value: object) => Object.values(value).every(part => Array.isArray(part) ? part.every(Number.isFinite) : Number.isFinite(part));

export interface Placement<V extends Vector2 | Vector3> {
  readonly square: number;
  readonly position: V | null;
  readonly rotation: (V extends Vector2 ? number : Vector3) | null;
  readonly scale: number | V | null;
  readonly pivot: V | null;
}

export function placed<V extends Vector2 | Vector3>({ position, rotation, scale, pivot }: Placement<V>) {
  if (!position || rotation === null || scale === null || !pivot) return null;
  const transform = transforms.from({ position, rotation, scale, pivot }) as Transform<V["length"]>;
  return finite(transform) ? { transform, position: vectors.plus(position, pivot) } : null;
}
