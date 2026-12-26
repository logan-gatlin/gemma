import type { Picture } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { compute } from "@gemma/graphics/pass.ts";

const cell = [128, 64], steps = [0.25, 0.4, 0.6, 0.8, 1], count = steps.length, sharp = steps[0] / 2;
const [wide, high] = cell.map(n => n + 2), size = { width: wide * (count + 1), height: high };

const hazing = `@group(0) @binding(0) var haze: texture_storage_2d<rgba16float, write>;
@group(0) @binding(1) var smoothly: sampler;
@group(0) @binding(2) var picture: texture_2d<f32>;
const pi = 3.14159265;
const steps = array<f32, ${count}>(${steps});
const rays = 128;
fn wayOf(uv: vec2f) -> vec3f {
  let turn = (2.0 * uv.x - 1.0) * pi;
  return vec3f(sin(turn) * sin(pi * uv.y), cos(pi * uv.y), cos(turn) * sin(pi * uv.y));
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(haze))) { return; }
  let which = id.x / ${wide}u;
  let n = wayOf((vec2f(vec2u(id.x % ${wide}u, id.y)) - 0.5) / vec2f(${cell}));
  let side = normalize(cross(select(vec3f(0, 1, 0), vec3f(1, 0, 0), abs(n.y) > 0.7), n));
  let up = cross(n, side);
  let whole = vec2f(textureDimensions(picture));
  var steps = steps;
  let a = pow(steps[min(which, ${count - 1}u)], 4.0);
  var sum = vec4f(0);
  for (var i = 0; i < rays; i++) {
    let share = (f32(i) + 0.5) / f32(rays);
    var rise = sqrt(1.0 - share);
    var odds = rise / pi;
    var weight = 1.0;
    if (which < ${count}u) {
      let c = (1.0 - share) / (1.0 + (a - 1.0) * share);
      let d = c * (a - 1.0) + 1.0;
      rise = 2.0 * c - 1.0;
      odds = a / (4.0 * pi * d * d);
      weight = rise;
    }
    if (rise <= 0.0) { continue; }
    let turn = 2.3999632 * f32(i);
    let way = rise * n + sqrt(1.0 - rise * rise) * (cos(turn) * side + sin(turn) * up);
    let uv = vec2f(0.5 + atan2(way.x, way.z) / (2.0 * pi), acos(clamp(way.y, -1.0, 1.0)) / pi);
    let each = 2.0 * pi * pi / (whole.x * whole.y) * max(sin(pi * uv.y), 0.1);
    sum += weight * vec4f(textureSampleLevel(picture, smoothly, uv, 1.0 + 0.5 * log2(1.0 / (f32(rays) * odds * each))).rgb, 1);
  }
  textureStore(haze, id.xy, vec4f(sum.rgb / sum.a, 1));
}`;

export const airs = () => [hazing, clearing];
export const hazeOf = memo((picture: Picture) => compute({ ...size, code: hazing, images: [picture], targets: { haze: "rgba16f" }, mipmaps: true }).haze);

const clearing = `@group(0) @binding(0) var sky: texture_storage_2d<rgba16float, write>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(sky))) { return; }
  let y = 1.0 - (2.0 * f32(id.y) + 1.0) / f32(textureDimensions(sky).y);
  let up = mix(vec3f(1.0, 0.97, 0.92), vec3f(0.78, 0.98, 1.3), smoothstep(0.0, 0.9, y));
  let down = mix(vec3f(0.62, 0.56, 0.5), vec3f(0.42, 0.37, 0.33), smoothstep(0.0, 0.9, -y));
  textureStore(sky, id.xy, vec4f(mix(down, up, smoothstep(-0.06, 0.06, y)), 1));
}`;
let clear: Picture | undefined;
export const clearSky = () => clear ??= compute({ width: 256, height: 128, code: clearing, targets: { sky: "rgba16f" } }).sky;

export const mirroring = `
@group(0) @binding(8) var gemmaSky: texture_2d<f32>;
@group(0) @binding(9) var gemmaHaze: texture_2d<f32>;
fn gemmaRound(way: vec3f) -> vec2f { return vec2f(0.5 + atan2(way.x, way.z) / 6.2831853, acos(clamp(way.y, -1.0, 1.0)) / 3.14159265); }
fn gemmaHazy(which: f32, way: vec3f) -> vec3f {
  let at = vec2f(${wide}.0 * which, 0) + 1.0 + gemmaRound(way) * vec2f(${cell});
  return textureSampleLevel(gemmaHaze, gemmaSmooth, at / vec2f(${size.width}, ${size.height}), 0.0).rgb;
}
fn gemmaClear(rough: f32, way: vec3f) -> vec3f {
  let whole = vec2f(textureDimensions(gemmaSky));
  let wide = max(2.0 * rough * rough, max(length(dpdx(way)), length(dpdy(way))));
  let level = max(0.0, log2(wide * whole.x / 6.2831853));
  let at = gemmaRound(way);
  let edge = min(0.5, 0.5 * exp2(level) / whole.y);
  return textureSampleLevel(gemmaSky, gemmaTiled, vec2f(at.x, clamp(at.y, edge, 1.0 - edge)), level).rgb;
}
fn gemmaMirrored(rough: f32, way: vec3f) -> vec3f {
  var steps = array<f32, ${count}>(${steps});
  if (rough < steps[0]) { return mix(gemmaClear(rough, way), gemmaHazy(0.0, way), saturate(rough / ${sharp} - 1.0)); }
  var low = 0;
  while (low < ${count - 2} && rough > steps[low + 1]) { low++; }
  return mix(gemmaHazy(f32(low), way), gemmaHazy(f32(low + 1), way), saturate((rough - steps[low]) / (steps[low + 1] - steps[low])));
}
fn gemmaSurrounded(t: GemmaThing, n: vec3f, v: vec3f, color: vec3f, open: f32) -> vec3f {
  let nv = clamp(dot(n, v), 1e-3, 1.0);
  let r = vec4f(-1, -0.0275, -0.572, 0.022) * t.roughness + vec4f(1, 0.0425, 1.04, -0.04);
  let part = vec2f(-1.04, 1.04) * (min(r.x * r.x, exp2(-9.28 * nv)) * r.x + r.y) + r.zw;
  let shine = mix(vec3f(0.04), color, t.metal) * part.x + part.y;
  return color * (1.0 - t.metal) * (1.0 - shine) * gemmaBounced(open, color) * gemmaHazy(${count}.0, n) + shine * mix(1.0, open, t.roughness) * gemmaMirrored(t.roughness, reflect(-v, n));
}`;
