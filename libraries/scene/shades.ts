import { memo } from "@gemma/core/internal.ts";
import { framed, language, type Program } from "@gemma/graphics/program.ts";

export const { program, diagnose, running, rows, sourceOptions } = language({
  begin: "size = gemmaView.size;", taken: ["shade"], hint: "Expected fn shade(s: Surface) -> vec3f", most: { textures: 11, lists: 3 },
  place: (i: number) => `@group(2) @binding(${i + 1})`,
  tools: `@group(1) @binding(11) var gemmaLookup: sampler;
var<private> gemmaGlobe: bool;
fn look(picture: texture_2d<f32>, uv: vec2f) -> vec4f {
  let at = vec2f(uv.x, 1 - uv.y);
  return gemmaSample(picture, gemmaLookup, gemmaGlobe, at, gemmaDelta(gemmaGlobe, dpdx(at)), gemmaDelta(gemmaGlobe, dpdy(at)));
}
${framed}
struct Surface {
  lit: vec3f, color: vec3f, normal: vec3f, toEye: vec3f, facing: vec2f, position: vec3f, depth: f32, uv: vec2f, at: vec2f, face: u32, objectID: u32,
}`,
  words: [["s.lit", "The color with the lamps on"], ["s.color", "The color without light"], ["s.normal", "The way out of the surface"],
    ["s.toEye", "The way to the camera"], ["s.facing", "The normal as seen, X and Y"], ["s.position", "Its place in the scene"],
    ["s.uv", "Its place on a texture, 0 to 1"], ["look(image, s.uv)", "The color of a texture there"], ["s.at", "This pixel, from the top left"],
    ["size", "Width and height in pixels"], ["fromMiddle(s.at)", "Its place from the middle, up is plus"], ["s.depth", "How far away it is"], ["s.face, s.objectID", "Which face, which object"]],
});

export const uniforms = memo((made: Program) => {
  const fields: string[] = [], numbers: number[] = [];
  const body = made.bare.replace(/(?<=[;{}])(\s*let\s+[a-zA-Z_]\w*\s*=\s*)(-?\d{1,8}\.\d{1,8})f?(?=\s*;)/g, (_, start: string, value: string) => {
    const name = "gemmaFloat" + fields.length;
    fields.push(name + ": f32");
    numbers.push(Number(value), 0, 0, 0);
    return start + "gemmaSettings." + name;
  });
  if (!fields.length || made.fault || fields.length + made.fields.length > 500) return { shader: made, numbers: [] };
  const shader = { ...made, fields: fields.concat(made.fields), code: made.code.replace(made.body, () => body) };
  return { shader, numbers };
});
