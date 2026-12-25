import { array, boolean, choice, literal, mesh, number, optional, points, string, struct, texture, transform, union, vector } from "@gemma/core";
import { spots } from "./places.js";

export const modes = ["Directional", "Ambient", "Point", "Spot"];
export const lightShape = struct({
  mode: choice(...modes), toward: vector(3), color: vector(3), intensity: number(),
  position: optional(vector(3)), angle: optional(number()), shadows: optional(boolean()),
}, "light");
export function lightFrom(around, above) {
  const [a, b] = [around, above].map(n => n * Math.PI / 180);
  return [Math.sin(a) * Math.cos(b), Math.sin(b), Math.cos(a) * Math.cos(b)];
}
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
export const geometry = mesh({ position: vector(3), normal: vector(3) }), solid = union(geometry, spots, linesShape);
export const placement = union(transform(2), transform(3));
export const materialShape = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape),
  roughness: optional(number()), metal: optional(number()), environment: optional(texture()), alpha: optional(choice("Cutout", "Blend")), repeat: optional(boolean()),
}, "material");
export const objectShape = struct({
  geometry: solid, placement: optional(placement), material: optional(materialShape),
}, "object");

export const thingsShape = union(spots, array(union(geometry, linesShape, objectShape, literal(null))));
export const listOf = things => things.points ? [things] : things;
