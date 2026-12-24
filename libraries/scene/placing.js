import { transform, transforms, union, vector } from "@gemma/core";

export function depths(shape) {
  if (shape.union) return [...new Set(shape.union.flatMap(depths))];
  return shape.fields ? [shape.fields.z ? 3 : 2] : [];
}
export const spread = (all, shape) => all.length > 1 ? union(...all.map(shape)) : shape(all[0]);

export function placed(dimensions) {
  return ({ shapes, connected }) => {
    const parent = connected.includes("parent") ? depths(shapes.parent) : [];
    const all = dimensions === 3 || !parent.length ? [dimensions] : parent;
    return { transform: spread(all, transform), position: spread(all, vector) };
  };
}

export function place({ parent, space, ...settings }) {
  const own = transforms.from(settings);
  const hub = settings.position.map((n, i) => n + settings.pivot[i]);
  if (!parent) return { transform: own, position: hub };
  if (space === "Local") return { transform: transforms.join(parent, own), position: transforms.point(parent, hub) };
  const turned = transforms.join(own, { ...parent, origin: parent.origin.map(() => 0) });
  const shift = v => turned.origin.map((_, i) => (parent.origin[i] ?? 0) + (v[i] ?? 0));
  return { transform: { ...turned, origin: shift(turned.origin) }, position: shift(hub) };
}

export const missing = ({ inputs, connected }) => connected.some(key => inputs[key] === null);
export const finite = value => Object.values(value).flat().every(Number.isFinite);
