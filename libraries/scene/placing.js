import { transforms, union, vectors } from "@gemma/core";

export function depths(shape) {
  if (shape.union) return [...new Set(shape.union.flatMap(depths))];
  return shape.fields ? [shape.fields.z ? 3 : 2] : [];
}
export const spread = (all, shape) => all.length > 1 ? union(...all.map(shape)) : shape(all[0]);

export const place = settings => ({
  transform: transforms.from(settings), position: vectors.plus(settings.position, settings.pivot),
});
export const finite = value => Object.values(value).flat().every(Number.isFinite);
