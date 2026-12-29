export const viewTypes = `struct GemmaView {
  matrix: mat4x4f, eye: vec3f, perspective: f32, forward: vec3f, count: f32, size: vec2f, near: f32, far: f32, shift: vec4f, least: f32, across: f32, corner: vec2f,
}
struct GemmaThing {
  x: vec3f, id: f32, y: vec3f, roughness: f32, z: vec3f, metal: f32, origin: vec3f, marks: f32, tint: vec4f,
  middle: vec3f, across: f32, reach: vec3f, down: f32, line: vec3f, rise: f32,
}`;

export const inTurn = (group: number) => `@group(${group}) @binding(0) var<uniform> gemmaRank: vec4u;
@group(${group}) @binding(1) var gemmaUnder: texture_depth_multisampled_2d;
@group(${group}) @binding(2) var gemmaBefore: texture_depth_2d;
@group(${group}) @binding(3) var gemmaHere: texture_depth_2d;
fn gemmaInTurn(at: vec4f) -> bool {
  let p = vec2u(at.xy);
  let z = at.z * 1.000001 + 1e-7;
  return (gemmaRank.x == 0u || textureLoad(gemmaBefore, p, 0) > z) && textureLoad(gemmaHere, min(p, textureDimensions(gemmaHere) - 1u), 0) <= z;
}`;
