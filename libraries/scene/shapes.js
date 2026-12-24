import { array, boolean, choice, mesh, number, optional, string, struct, texture, transform, union, vector } from "@gemma/core";

export const modes = ["Directional", "Ambient", "Point", "Spot"];
export const lightShape = struct({
  mode: choice(...modes), toward: vector(3), color: vector(3), intensity: number(),
  position: optional(vector(3)), angle: optional(number()), shadows: optional(boolean()),
}, "light");
export function lightFrom(around, above) {
  const [a, b] = [around, above].map(n => n * Math.PI / 180);
  return [Math.sin(a) * Math.cos(b), Math.sin(b), Math.cos(a) * Math.cos(b)];
}
export const shaderShape = struct({ source: string() }, "surface shader");
export const standard = `fn shade(s: Surface) -> vec3f {
  return s.lit;
}`;
export const surfaceType = `struct Surface {
  color: vec3f, lit: vec3f, normal: vec3f, position: vec3f, depth: f32, uv: vec2f,
  meshUV: vec2f, face: u32, objectID: u32,
}`;

export const geometry = mesh({ position: vector(3), normal: vector(3) });
export const placement = union(transform(2), transform(3));
export const materialShape = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape),
  roughness: optional(number()), metal: optional(number()), environment: optional(texture()), alpha: optional(choice("Cutout", "Blend")),
}, "material");
export const objectShape = struct({
  geometry, placement: optional(placement), material: optional(materialShape),
}, "object");

export const thingsShape = union(geometry, array(geometry), objectShape, array(objectShape));
