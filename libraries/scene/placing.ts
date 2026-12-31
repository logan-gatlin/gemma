import { transforms, type Kind, type Transform, type Vector2, type Vector3 } from "@gemma/core";
import { union, vectors } from "@gemma/core/internal.ts";

export function depths(shape: Kind): (2 | 3)[] {
  if (shape.union) return [...new Set(shape.union.flatMap(depths))];
  return shape.fields ? [shape.fields.z ? 3 : 2] : [];
}
export const spread = <T>(all: readonly (2 | 3)[], shape: (dimensions: 2 | 3) => Kind<T>) => all.length > 1 ? union(...all.map(shape)) : shape(all[0]);

export const finite = (value: object) => Object.values(value).every(part => Array.isArray(part) ? part.every(Number.isFinite) : Number.isFinite(part));

export interface Placement<V extends Vector2 | Vector3> {
  readonly position: V;
  readonly rotation: V extends Vector2 ? number : Vector3;
  readonly scale: number | V;
  readonly pivot: V;
}

export function placed<V extends Vector2 | Vector3>({ position, rotation, scale, pivot }: Placement<V>) {
  const transform = transforms.from({ position, rotation, scale, pivot }) as Transform<V["length"]>;
  if (!finite(transform)) throw "The transform is too large";
  return { transform, position: vectors.plus(position, pivot) };
}
