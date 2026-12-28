import { union, type Kind } from "@gemma/core";

export function depths(shape: Kind): (2 | 3)[] {
  if (shape.union) return [...new Set(shape.union.flatMap(depths))];
  return shape.fields ? [shape.fields.z ? 3 : 2] : [];
}
export const spread = <T>(all: readonly (2 | 3)[], shape: (dimensions: 2 | 3) => Kind<T>) => all.length > 1 ? union(...all.map(shape)) : shape(all[0]);

export const finite = (value: object) => Object.values(value).every(part => Array.isArray(part) ? part.every(Number.isFinite) : Number.isFinite(part));
