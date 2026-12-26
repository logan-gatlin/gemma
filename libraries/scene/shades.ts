import { fieldsOf, language, type Program } from "@gemma/graphics/program.ts";
import { shading } from "./wgsl.ts";

export const { program, judge, page } = language({
  taken: ["shade", "size"], hint: "Expected fn shade(s: Surface) -> vec3f", most: { pictures: 11, lists: 3 },
  place: (i: number) => `@group(2) @binding(${i + 1})`,
  tools: `fn look(picture: texture_2d<f32>, uv: vec2f) -> vec4f { return textureSample(picture, gemmaSmooth, vec2f(uv.x, 1 - uv.y)); }
var<private> size: vec2f;
struct Surface {
  color: vec3f, lit: vec3f, normal: vec3f, toEye: vec3f, facing: vec2f, position: vec3f, depth: f32, uv: vec2f, at: vec2f, face: u32, objectID: u32,
}`,
  words: [["s.lit", "The color with the lamps on"], ["s.color", "The color without light"], ["s.normal", "The way out of the surface"],
    ["s.toEye", "The way to the camera"], ["s.facing", "The normal as seen, X and Y"], ["s.position", "Its place in the scene"],
    ["s.uv", "Its place on a picture, 0 to 1"], ["look(image, s.uv)", "The color of a picture there"], ["s.at", "This pixel, from the top left"],
    ["size", "Width and height in pixels"], ["s.depth", "How far away it is"], ["s.face, s.objectID", "Which face, which object"]],
});
export const shaded = (made: Program) => shading(made, fieldsOf(made));
