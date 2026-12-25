import { array, boolean, choice, literal, mesh, number, optional, points, string, struct, texture, transform, transforms, union, vector } from "@gemma/core";
import { spots } from "./places.js";

export const lightShape = struct({
  color: vector(3), intensity: number(), toward: optional(vector(3)),
  position: optional(vector(3)), cone: optional(number()), size: optional(number()), shadows: optional(boolean()), image: optional(texture()),
}, "light");
export const isAmbient = light => !light.toward;
export const lightFrom = (rotation, tilt) => transforms.from({ rotation: [-tilt, rotation, 0] }).z;
const written = {
  source: string(), numbers: array(number()), images: array(struct({ picture: optional(texture()) })), lists: array(struct({ numbers: array(number()) })),
};
export const shaderShape = struct(written, "surface shader"), forceShape = struct(written, "force");
export const standard = Object.freeze({
  source: `fn shade(s: Surface) -> vec3f {
  return s.lit;
}`, numbers: [0, 0, 0, 0], images: [], lists: [],
});

export const linesShape = struct({ points: spots, links: points({ from: number(), to: number(), opacity: optional(number()) }, "link"), width: number() }, "lines");
export const geometry = mesh({ position: vector(3), normal: vector(3) });
export const placement = union(transform(3), transform(2));
export const materialShape = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape),
  roughness: optional(number()), metal: optional(number()), alpha: optional(choice("Cutout", "Blend")), repeat: optional(boolean()),
}, "material");
export const objectShape = struct({
  geometry: union(geometry, spots, linesShape), placement: optional(placement), material: optional(materialShape),
}, "object");

export const thingsShape = union(array(union(objectShape, geometry, linesShape, literal(null))), spots);
export const listOf = things => things.points ? [things] : things;
export function placeIn(rows, index) {
  let row = 0;
  for (let size; index >= (size = rows[row] ? listOf(rows[row]).length : 1); row++) index -= size;
  return [row, index];
}
export const calledIn = (rows, first) => index => {
  const [row, item] = placeIn(rows, index), name = rows.length > 1 ? "Object " + (row + first) : "Object";
  return listOf(rows[row]).length > 1 ? "Item " + item + " of " + name : name;
};
export const thingsOf = rows => rows.length === 1 ? listOf(rows[0]) : rows.flatMap(row => row ? listOf(row) : [null]);
