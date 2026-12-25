import { array, boolean, choice, literal, mesh, number, optional, points, string, struct, texture, transform, transforms, union, vector } from "@gemma/core";
import { spots } from "./places.js";

export const lightShape = struct({
  color: vector(3), intensity: number(), toward: optional(vector(3)),
  position: optional(vector(3)), cone: optional(number()), size: optional(number()), shadows: optional(boolean()),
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
export const placement = union(transform(2), transform(3));
export const materialShape = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape),
  roughness: optional(number()), metal: optional(number()), environment: optional(texture()), alpha: optional(choice("Cutout", "Blend")), repeat: optional(boolean()),
}, "material");
export const objectShape = struct({
  geometry: union(geometry, spots, linesShape), placement: optional(placement), material: optional(materialShape),
}, "object");

export const thingsShape = union(spots, array(union(geometry, linesShape, objectShape, literal(null))));
export const listOf = things => things.points ? [things] : things;
export const thingsOf = rows => rows.length === 1 ? listOf(rows[0]) : rows.flatMap(listOf);
export const numbered = name => (i, count) => count === 1 ? name : name + " " + (i + 1);
