import { marks } from "./things.js";

export const shadowing = `
struct GemmaSight { matrix: mat4x4f, eye: vec3f, pixel: f32, forward: vec3f, local: f32, corner: vec2f, size: f32, reach: f32 }
@group(0) @binding(3) var<storage, read> gemmaSights: array<GemmaSight>;
@group(0) @binding(5) var gemmaCompare: sampler_comparison;
@group(0) @binding(6) var gemmaSheet: texture_depth_2d;
fn gemmaVisible(first: u32, count: u32, position: vec3f, normal: vec3f, toward: vec3f) -> f32 {
  let out = select(-normal, normal, dot(normal, toward) >= 0.0);
  for (var i = first; i < first + count; i++) {
    let sight = gemmaSights[i];
    let pixel = sight.pixel * select(1.0, dot(position - sight.eye, sight.forward), sight.local > 0.0);
    let q = sight.matrix * vec4f(position + pixel * (2.0 * out + 1.5 * toward), 1);
    if (q.w <= 0.0 || any(abs(q.xy) > vec2f(q.w * sight.reach))) { continue; }
    let at = sight.corner + sight.size * (q.xy / q.w * vec2f(0.5, -0.5) + 0.5);
    var sum = 0.0;
    for (var y = -1.0; y <= 1.0; y += 1.0) { for (var x = -1.0; x <= 1.0; x += 1.0) {
      let spot = clamp(at + vec2f(x, y), sight.corner + 0.5, sight.corner + sight.size - 0.5);
      sum += textureSampleCompareLevel(gemmaSheet, gemmaCompare, spot / vec2f(textureDimensions(gemmaSheet)), q.z / q.w);
    } }
    return sum / 9.0;
  }
  return 1.0;
}`;

export const lighting = `
struct GemmaLamp {
  toward: vec3f, ambient: f32, color: vec3f, power: f32, origin: vec3f, local: f32, cone: f32, first: f32, count: f32, rest: f32,
}
@group(0) @binding(2) var<storage, read> gemmaLamps: array<GemmaLamp>;
fn gemmaReflection(t: GemmaThing, v: vec3f, n: vec3f, color: vec3f) -> vec3f {
  let ray = reflect(-v, n);
  let st = vec2f(0.5 + atan2(ray.x, ray.z) / 6.2831853, acos(clamp(ray.y, -1.0, 1.0)) / 3.14159265);
  let f0 = mix(vec3f(0.04), color, t.metal);
  let fresnel = f0 + (1.0 - f0) * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
  let lod = t.roughness * f32(textureNumLevels(gemmaAround) - 1u);
  return fresnel * textureSampleLevel(gemmaAround, gemmaSmooth, st, lod).rgb;
}
fn gemmaSheen(t: GemmaThing, n: vec3f, l: vec3f, v: vec3f, color: vec3f) -> vec3f {
  let nl = clamp(dot(n, l), 0.0, 1.0);
  let nv = clamp(dot(n, v), 0.0001, 1.0);
  if (nl <= 0.0) { return vec3f(0); }
  let h = normalize(l + v);
  let nh = clamp(dot(n, h), 0.0, 1.0);
  let vh = clamp(dot(v, h), 0.0, 1.0);
  let a = t.roughness * t.roughness;
  let d = nh * nh * (a * a - 1.0) + 1.0;
  let distribution = a * a / (d * d);
  let k = (t.roughness + 1.0) * (t.roughness + 1.0) / 8.0;
  let geometry = nl / mix(nl, 1.0, k) * nv / mix(nv, 1.0, k);
  let f0 = mix(vec3f(0.04), color, t.metal);
  let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
  let diffuse = (1.0 - f) * color * (1.0 - t.metal);
  return diffuse * nl + distribution * geometry * f / (4.0 * nv);
}
fn gemmaLit(t: GemmaThing, position: vec3f, normal: vec3f, toEye: vec3f, color: vec3f) -> vec3f {
  let shiny = t.roughness >= 0.0;
  var sum = vec3f(0);
  if (shiny && (u32(t.marks) & ${marks.around}u) != 0u) { sum = gemmaReflection(t, toEye, normal, color); }
  for (var i = 0u; i < u32(gemmaView.count); i++) {
    let lamp = gemmaLamps[i];
    if (lamp.ambient > 0.0) {
      sum += lamp.color * lamp.power * color;
      continue;
    }
    var toward = lamp.toward;
    var power = lamp.power;
    if (lamp.local > 0.0) {
      let ray = lamp.origin - position;
      let d2 = max(1e-6, dot(ray, ray));
      toward = ray * inverseSqrt(d2);
      power /= d2;
      if (lamp.cone > 0.0) { power *= smoothstep(lamp.cone, mix(lamp.cone, 1.0, 0.15), dot(toward, lamp.toward)); }
    }
    if (power == 0.0 || dot(normal, toward) <= 0.0) { continue; }
    power *= gemmaVisible(u32(lamp.first), u32(lamp.count), position, normal, toward);
    if (shiny) { sum += lamp.color * power * gemmaSheen(t, normal, toward, toEye, color); }
    else { sum += lamp.color * power * dot(normal, toward) * color; }
  }
  return sum;
}`;
