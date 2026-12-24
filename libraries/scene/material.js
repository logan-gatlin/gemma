import { boolean, choice, mesh, number, optional, string, struct, texture, transform, union, vector } from "@gemma/core";

export const modes = ["Directional", "Ambient", "Point", "Spot"];
export const lightShape = struct({
  mode: choice(...modes), toward: vector(3), color: vector(3), intensity: number(),
  position: optional(vector(3)), reach: optional(number()), angle: optional(number()), shadows: optional(boolean()),
}, "light");
export const sampling = ["Off", "5×", "9×"];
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
export const coating = struct({
  tint: vector(4), image: optional(texture()), shader: optional(shaderShape),
  roughness: optional(number()), metal: optional(number()), environment: optional(texture()), alpha: optional(choice("Cutout", "Blend")),
}, "material");
export const objectShape = struct({
  geometry, placement: optional(placement), material: optional(coating),
}, "object");

export const frameShape = struct({
  color: texture({ format: "rgba16f" }), depth: texture({ format: "r32f" }), ids: texture({ format: "r32f" }),
}, "raw frame");
export const linear = c => c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
export const display = c => c <= 0.0031308 ? c * 12.92 : 1.055 * c ** (1 / 2.4) - 0.055;
export const transfer = `fn linearRGB(c: vec3f) -> vec3f {
  return select(pow(max(vec3f(0), (c + 0.055) / 1.055), vec3f(2.4)), c / 12.92, c <= vec3f(0.04045));
}
fn displayRGB(c: vec3f) -> vec3f {
  return select(1.055 * pow(max(c, vec3f(0)), vec3f(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3f(0.0031308));
}`;
