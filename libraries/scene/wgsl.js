import { light } from "@gemma/core";
import { lighting, shadowing } from "./lighting.js";
import { surfaceType } from "./shapes.js";
import { marks } from "./things.js";

const whole = "0.999", taps = "array<vec2f, 4>(vec2f(-0.125, -0.375), vec2f(0.375, -0.125), vec2f(-0.375, 0.125), vec2f(0.125, 0.375))";

const placing = `
struct GemmaView {
  matrix: mat4x4f, eye: vec3f, perspective: f32, forward: vec3f, count: f32, size: vec2f, near: f32, far: f32,
}
struct GemmaThing { x: vec3f, id: f32, y: vec3f, roughness: f32, z: vec3f, metal: f32, origin: vec3f, marks: f32, tint: vec4f }
@group(0) @binding(0) var<uniform> gemmaView: GemmaView;
@group(0) @binding(1) var<storage, read> gemmaThings: array<GemmaThing>;
@group(0) @binding(4) var gemmaSmooth: sampler;
@group(1) @binding(0) var gemmaArt: texture_2d<f32>;
@group(1) @binding(1) var gemmaAround: texture_2d<f32>;
struct GemmaPoint {
  @builtin(position) at: vec4f,
  @location(0) @interpolate(perspective, centroid) position: vec3f,
  @location(1) @interpolate(perspective, centroid) normal: vec3f,
  @location(2) @interpolate(perspective, centroid) uv: vec2f,
  @location(3) @interpolate(perspective, centroid) color: vec4f,
  @location(4) middle: vec2f,
  @location(5) @interpolate(flat) thing: u32,
  @location(6) @interpolate(flat) face: u32,
}
@vertex fn gemmaPlace(@builtin(instance_index) thing: u32, @location(0) position: vec3f, @location(1) normal: vec3f,
    @location(2) uv: vec2f, @location(3) face: f32, @location(4) color: vec4f) -> GemmaPoint {
  let t = gemmaThings[thing];
  let p = t.x * position.x + t.y * position.y + t.z * position.z + t.origin;
  let n = cross(t.y, t.z) * normal.x + cross(t.z, t.x) * normal.y + cross(t.x, t.y) * normal.z;
  let paint = min(vec3f(1), t.tint.rgb * linearRGB(max(vec3f(0), color.rgb)));
  return GemmaPoint(gemmaView.matrix * vec4f(p, 1), p, n / max(length(n), 1e-30), uv,
    vec4f(paint, t.tint.a * saturate(color.a)), uv, thing, u32(face));
}
fn gemmaDepth(p: GemmaPoint) -> f32 { return clamp(dot(p.position, gemmaView.forward), gemmaView.near, gemmaView.far); }
fn gemmaIs(p: GemmaPoint, mark: u32) -> bool { return (u32(gemmaThings[p.thing].marks) & mark) != 0u; }
fn gemmaPainted(uv: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
  return textureSampleGrad(gemmaArt, gemmaSmooth, vec2f(uv.x, 1.0 - uv.y), dx, dy);
}
fn gemmaLook(p: GemmaPoint) -> vec4f {
  let dx = dpdx(p.middle) * vec2f(1, -1);
  let dy = dpdy(p.middle) * vec2f(1, -1);
  return select(vec4f(1), gemmaPainted(p.uv, dx, dy), gemmaIs(p, ${marks.art}u));
}
fn gemmaHoles(p: GemmaPoint) -> u32 {
  if (!gemmaIs(p, ${marks.art}u)) { return 15u; }
  let dx = dpdx(p.middle);
  let dy = dpdy(p.middle);
  let taps = ${taps};
  var mask = 0u;
  for (var k = 0u; k < 4u; k++) {
    let a = gemmaPainted(p.middle + taps[k].x * dx + taps[k].y * dy, dx * vec2f(1, -1), dy * vec2f(1, -1)).a;
    mask |= select(0u, 1u << k, a >= 0.5);
  }
  return mask;
}
fn gemmaSolid(p: GemmaPoint) -> bool {
  return p.color.a >= ${whole} && gemmaLook(p).a >= select(0.5, ${whole}, gemmaIs(p, ${marks.soft}u));
}
`;

export const plain = `diagnostic(off, derivative_uniformity);
${light.wgsl}
${placing}
@fragment fn gemmaCast(p: GemmaPoint) {
  if (p.color.a * gemmaLook(p).a < 0.5) { discard; }
}
struct GemmaMeasure { @location(0) depth: vec4f, @location(1) id: vec4f }
fn gemmaMeasured(p: GemmaPoint) -> GemmaMeasure {
  return GemmaMeasure(vec4f(gemmaDepth(p)), vec4f(gemmaThings[p.thing].id));
}
@fragment fn gemmaMeasure(p: GemmaPoint) -> GemmaMeasure { return gemmaMeasured(p); }
@fragment fn gemmaMeasureCut(p: GemmaPoint) -> GemmaMeasure {
  if (!gemmaSolid(p)) { discard; }
  return gemmaMeasured(p);
}`;

export const shading = source => `diagnostic(off, derivative_uniformity);
${source}
${surfaceType}
${light.wgsl}
${placing}
${shadowing}
${lighting}
fn gemmaShade(p: GemmaPoint, front: bool, art: vec4f) -> vec3f {
  let t = gemmaThings[p.thing];
  let normal = p.normal / max(length(p.normal), 1e-30) * select(-1.0, 1.0, front);
  let color = p.color.rgb * art.rgb / max(art.a, 1e-5);
  let toEye = select(-gemmaView.forward, normalize(-p.position), gemmaView.perspective > 0.0);
  let rgb = shade(Surface(color, gemmaLit(t, p.position, normal, toEye, color), normal, p.position + gemmaView.eye, gemmaDepth(p),
    p.at.xy / gemmaView.size, p.uv, p.face, u32(t.id)));
  return clamp(rgb, vec3f(-65504), vec3f(65504));
}
@fragment fn gemmaPaint(p: GemmaPoint, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  return vec4f(gemmaShade(p, front, vec4f(1)), 1);
}
struct GemmaCut { @location(0) color: vec4f, @builtin(sample_mask) mask: u32 }
@fragment fn gemmaPaintCut(p: GemmaPoint, @builtin(front_facing) front: bool) -> GemmaCut {
  let art = gemmaLook(p);
  let soft = gemmaIs(p, ${marks.soft}u);
  let mask = select(gemmaHoles(p), 15u, soft);
  if (p.color.a < ${whole} || mask == 0u || (soft && art.a < ${whole})) { discard; }
  return GemmaCut(vec4f(gemmaShade(p, front, art), 1), mask);
}
struct GemmaVeil { color: vec2u, depth: f32, next: u32 }
@group(2) @binding(0) var<storage, read_write> gemmaHeads: array<atomic<u32>>;
@group(2) @binding(1) var<storage, read_write> gemmaVeils: array<GemmaVeil>;
@group(2) @binding(2) var gemmaFloor: texture_depth_multisampled_2d;
@fragment fn gemmaLay(p: GemmaPoint, @builtin(front_facing) front: bool, @builtin(sample_mask) covered: u32) {
  let art = gemmaLook(p);
  let holes = gemmaHoles(p);
  let slope = vec2f(dpdx(p.at.z), dpdy(p.at.z));
  let soft = gemmaIs(p, ${marks.soft}u);
  let t = gemmaThings[p.thing];
  let outside = front == (dot(t.x, cross(t.y, t.z)) >= 0.0);
  let a = p.color.a * select(1.0, art.a, soft);
  if (a <= 0.0 || a >= ${whole} || (!outside && gemmaIs(p, ${marks.closed}u))) { return; }
  let pixel = vec2u(p.at.xy);
  let taps = ${taps};
  var seen = covered & select(holes, 15u, soft);
  for (var k = 0u; k < 4u; k++) {
    if (p.at.z + dot(slope, taps[k]) <= textureLoad(gemmaFloor, pixel, k)) { seen &= ~(1u << k); }
  }
  if (seen == 0u) { return; }
  let color = vec4f(gemmaShade(p, front, art), 1) * a;
  let i = atomicAdd(&gemmaHeads[0], 1u);
  if (i >= arrayLength(&gemmaVeils)) { return; }
  let next = atomicExchange(&gemmaHeads[1u + pixel.y * u32(gemmaView.size.x) + pixel.x], i + 1u);
  gemmaVeils[i] = GemmaVeil(vec2u(pack2x16float(color.rg), pack2x16float(color.ba)), p.at.z, next | (seen << 28u));
}`;

export const gather = `struct Veil { color: vec2u, depth: f32, next: u32 }
@group(0) @binding(0) var<storage, read> heads: array<u32>;
@group(0) @binding(1) var<storage, read> veils: array<Veil>;
@group(0) @binding(2) var under: texture_multisampled_2d<f32>;
@vertex fn whole(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 0.0, 1.0);
}
fn deeper(a: Veil, b: Veil) -> bool { return a.depth < b.depth || (a.depth == b.depth && a.color.x < b.color.x); }
@fragment fn gather(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2u(at.xy);
  var link = heads[1u + p.y * textureDimensions(under).x + p.x] & 0xfffffffu;
  var order: array<u32, 32>;
  var count = 0u;
  while (link != 0u) {
    let veil = link - 1u;
    var at = count;
    while (at > 0u && deeper(veils[order[at - 1u]], veils[veil])) {
      if (at < 32u) { order[at] = order[at - 1u]; }
      at--;
    }
    if (at < 32u) { order[at] = veil; }
    count = min(32u, count + 1u);
    link = veils[veil].next & 0xfffffffu;
  }
  var sum = vec4f(0);
  for (var k = 0u; k < 4u; k++) {
    var c = vec4f(0);
    for (var i = 0u; i < count; i++) {
      let veil = veils[order[i]];
      if (((veil.next >> (28u + k)) & 1u) == 0u) { continue; }
      c += (1.0 - c.a) * vec4f(unpack2x16float(veil.color.x), unpack2x16float(veil.color.y));
    }
    sum += c + (1.0 - c.a) * textureLoad(under, p, k);
  }
  return sum / 4.0;
}`;
