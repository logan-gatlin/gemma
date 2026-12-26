import { cornered } from "./corners.ts";
import { mirroring } from "./sky.ts";

export const stages = { whole: 0, apart: 1, dots: 2, again: 3 }, shares = 1023, steep = shares / 12;
export const shadowing = `
struct GemmaSight {
  matrix: mat4x4f, eye: vec3f, point: f32, forward: vec3f, local: f32, corner: vec2f, layer: f32, size: f32, margin: f32, spread: f32, below: f32,
}
@group(0) @binding(3) var<storage, read> gemmaSights: array<GemmaSight>;
@group(0) @binding(5) var gemmaCompare: sampler_comparison;
@group(0) @binding(6) var gemmaSheet: texture_depth_2d_array;
const gemmaLeast = 1.25;
var<private> gemmaTurn = 0.0;
var<private> gemmaEven = 0.0;
var<private> gemmaRamp = vec2f(0);
var<private> gemmaAcross = vec3f(0);
var<private> gemmaDown = vec3f(0);
var<private> gemmaKept: array<f32, 4>;
var<private> gemmaFirst = 0.0;
var<private> gemmaOwn = 0.0;
fn gemmaScatter(at: vec2f) {
  let q = floor(at) % 2.0;
  gemmaTurn = fract(52.9829189 * fract(dot(floor(at / 2.0), vec2f(0.06711056, 0.00583715))) + 0.25 * (2.0 * q.x + 3.0 * q.y));
}
fn gemmaSmoothed(value: f32, at: vec2f) -> f32 {
  let q = 0.5 - floor(at) % 2.0;
  let own = vec3f(value, gemmaRamp);
  let row = own + q.x * dpdxFine(own);
  let all = row + q.y * dpdyFine(row);
  return saturate(all.x - dot(all.yz, q));
}
fn gemmaDisc(i: i32, count: i32) -> vec2f {
  let angle = 2.3999632 * f32(i) + 6.2831853 * gemmaTurn;
  return sqrt((f32(i) + 0.5) / f32(count)) * vec2f(cos(angle), sin(angle));
}
fn gemmaFront(sight: GemmaSight, at: vec2f, level: i32) -> f32 {
  return textureLoad(gemmaSheet, vec2i(at) >> vec2u(u32(level)), i32(sight.layer), level);
}
fn gemmaNearest(sight: GemmaSight, at: vec2f, z: f32, slope: vec2f, radius: f32) -> f32 {
  let level = clamp(i32(ceil(log2(radius))), 0, 9);
  let cell = f32(1 << u32(level));
  let first = floor((at - radius) / cell);
  var front = z;
  for (var i = 0; i < 9; i++) {
    let low = (first + vec2f(f32(i % 3), f32(i / 3))) * cell;
    let away = length(max(max(low - at, at - low - cell), vec2f(0)));
    let found = gemmaFront(sight, low + 0.5 * cell, level);
    let own = select(0.0, dot(slope, low + 0.5 - at), level == 0);
    if (found - z > max(own, (away - 0.5) / sight.spread)) { front = max(front, found); }
  }
  return front;
}
fn gemmaSharp(sight: GemmaSight, at: vec2f, z: f32, slope: vec2f, wide: f32) -> f32 {
  var open = 0.0;
  var middle = vec2f(0);
  gemmaRamp = vec2f(0);
  for (var i = 0; i < 16; i++) {
    let way = wide * gemmaDisc(i, 16);
    let lit = textureSampleCompareLevel(gemmaSheet, gemmaCompare, (at + way) / vec2f(textureDimensions(gemmaSheet)), i32(sight.layer), z + max(0.0, dot(slope, way)));
    open += lit;
    middle += way;
    gemmaRamp += lit * way;
  }
  gemmaRamp = 3.0 / (16.0 * wide * wide) * (gemmaRamp - open / 16.0 * middle);
  return open / 16.0;
}
const gemmaRims = array<f32, 9>(0.0, 0.06, 0.12, 0.22, 0.35, 0.52, 0.7, 0.86, 1.0);
fn gemmaSoft(sight: GemmaSight, at: vec2f, z: f32, slope: vec2f, wide: f32, spread: f32) -> f32 {
  var rims = gemmaRims;
  var covered = 0u;
  var lean = vec2f(0);
  gemmaRamp = vec2f(0);
  let steep = length(slope);
  var levels: array<i32, 8>;
  for (var k = 0; k < 8; k++) { levels[k] = clamp(i32(floor(log2(0.7 * wide * (rims[k + 1] - rims[k])))), 0, 9); }
  for (var i = 0; i < 12; i++) {
    if (i == 6 && covered == 192u) { return 0.0; }
    let angle = 0.5235988 * (f32((i * 7) % 12) + gemmaTurn);
    let way = vec2f(cos(angle), sin(angle));
    let share = fract(gemmaTurn * 7.0 + 0.618 * f32(i));
    let tilt = dot(slope, way);
    var bits = 0u;
    var last = 32u;
    for (var k = 0; k < 8; k++) {
      let low = wide * rims[k];
      let high = wide * rims[k + 1];
      let r = mix(low, high, share);
      let level = levels[k];
      let own = r * tilt + f32(1 << u32(level)) * steep * f32(level > 0);
      let deep = gemmaFront(sight, at + r * way, level) - z;
      if (deep <= max(0.0, own)) {
        last = 32u;
        continue;
      }
      let edges = saturate(vec2f(low, high) / (deep * spread));
      let span = vec2u(round(32.0 * edges * edges));
      let first = min(span.x, last);
      if (span.y > first) { bits |= (0xffffffffu >> (32u - (span.y - first))) << first; }
      last = span.y;
    }
    covered += countOneBits(bits);
    lean += f32(countOneBits(bits >> 16u)) * way;
  }
  gemmaRamp = -2.3 / (192.0 * wide) * lean;
  return 1.0 - f32(covered) / 384.0;
}
fn gemmaVisibleFrom(sight: GemmaSight, at: vec2f, z: f32, slope: vec2f) -> f32 {
  var radius = sight.margin;
  var front = 1.0;
  for (var i = 0; i < 5; i++) {
    front = gemmaNearest(sight, at, z, slope, radius);
    let next = max((front - z) * sight.spread, 1.0);
    let close = next > 0.7 * radius && radius > gemmaLeast;
    radius = min(radius, next);
    if (close || front <= z) { break; }
  }
  if (front <= z) { return 1.0; }
  gemmaFirst = front;
  let soft = smoothstep(3.0, 5.0, radius);
  gemmaEven = radius;
  var open = vec2f(0);
  var ramp = vec2f(0);
  if (soft < 1.0) { open.x = gemmaSharp(sight, at, z, slope, max(radius, gemmaLeast)); ramp = gemmaRamp; }
  if (soft > 0.0) { open.y = gemmaSoft(sight, at, z, slope, radius, min(sight.spread, radius / (front - z))); }
  gemmaRamp = mix(ramp, gemmaRamp, soft);
  return mix(open.x, open.y, soft);
}
fn gemmaTold(front: f32) -> f32 { return exp2(-f32(bitcast<u32>(front) & ${shares}u) / ${steep}); }
fn gemmaBlocking(sight: GemmaSight, at: vec2f, way: vec2f, z: f32, slope: vec2f) -> f32 {
  let level = clamp(i32(log2(0.35 * max(length(way) * 1.4, gemmaLeast))), 0, 9);
  let front = gemmaFront(sight, at + way, level);
  return select(0.0, front, front - z > max(0.0, dot(slope, way) + length(slope) * f32(1 << u32(level)) * f32(level > 0)));
}
fn gemmaVeiled(sight: GemmaSight, at: vec2f, z: f32, slope: vec2f) -> f32 {
  let solid = gemmaVisibleFrom(sight, at, z, slope);
  if (sight.below == 0.0 || solid == 0.0) { return solid; }
  let even = gemmaEven;
  let ramp = gemmaRamp;
  var veils = sight;
  veils.layer += sight.below;
  gemmaEven = 0.0;
  gemmaRamp = vec2f(0);
  let shut = 1.0 - gemmaVisibleFrom(veils, at, z, slope);
  if (shut == 0.0) {
    gemmaEven = even;
    gemmaRamp = ramp;
    return solid;
  }
  var through = vec2f(0);
  var veiled = vec2f(0);
  var clear = 0.0;
  for (var i = 0; i < 16; i++) {
    let way = gemmaDisc(i, 16);
    let front = gemmaBlocking(veils, at, max(gemmaEven, gemmaLeast) * way, z, slope);
    let open = f32(solid == 1.0 || gemmaBlocking(sight, at, max(even, gemmaLeast) * way, z, slope) == 0.0);
    clear += open;
    if (front > 0.0) {
      veiled += vec2f(1, open);
      through += gemmaTold(front) * vec2f(1, open);
    }
  }
  var told = gemmaTold(gemmaFirst);
  if (veiled.x > 0.0) { told = through.x / veiled.x; }
  if (veiled.y > 0.0) { told = through.y / veiled.y; }
  let dark = 1.0 - min(1.0, told / (1.0 - gemmaOwn));
  let share = min(1.0 / solid, select(1e9, 16.0 * veiled.y / max(1.0, clear * veiled.x), clear > 0.0 && veiled.x > 0.0));
  let held = dark * share;
  let open = 1.0 - dark * mix(select(min(1.0, share * shut), veiled.y / max(1.0, clear), clear > 0.0), min(1.0, share * shut), solid);
  gemmaRamp = open * ramp + solid * held * gemmaRamp;
  gemmaEven = max(even, gemmaEven);
  return solid * open;
}
fn gemmaSlope(sight: GemmaSight, q: vec4f, normal: vec3f, step: f32) -> vec2f {
  let side = normalize(cross(normal, select(vec3f(1, 0, 0), vec3f(0, 1, 0), abs(normal.x) > 0.7)));
  let a = q + sight.matrix * vec4f(step * side, 0);
  let b = q + sight.matrix * vec4f(step * cross(normal, side), 0);
  let u = a.xyz / a.w - q.xyz / q.w;
  let v = b.xyz / b.w - q.xyz / q.w;
  let area = u.x * v.y - u.y * v.x;
  let slope = vec2f(u.z * v.y - v.z * u.y, u.z * v.x - v.z * u.x) * 2.0 / sight.size;
  return slope / max(abs(area), sight.spread * length(slope)) * sign(area);
}
fn gemmaMoved(sight: GemmaSight, q: vec4f, way: vec3f) -> vec2f {
  let to = q + sight.matrix * vec4f(way, 0);
  return sight.size * (to.xy / to.w - q.xy / q.w) * vec2f(0.5, -0.5);
}
fn gemmaVisible(first: u32, count: u32, position: vec3f, normal: vec3f, toward: vec3f) -> f32 {
  let out = select(-normal, normal, dot(normal, toward) >= 0.0);
  let last = first + count;
  var i = first;
  var point = 0.0;
  var q = vec4f(0);
  for (; i < last; i++) {
    let sight = gemmaSights[i];
    point = sight.point * select(1.0, dot(position - sight.eye, sight.forward), sight.local > 0.0);
    q = sight.matrix * vec4f(position + point * (out + 0.5 * toward), 1);
    if (q.w > 0.0 && max(abs(q.x), abs(q.y)) <= q.w * (1.0 - (2.0 + 2.0 * gemmaTurn) * sight.margin / sight.size)) { break; }
  }
  if (i == last) { return 1.0; }
  let sight = gemmaSights[i];
  let at = sight.corner + sight.size * (q.xy / q.w * vec2f(0.5, -0.5) + 0.5);
  let open = gemmaVeiled(sight, at, q.z / q.w, gemmaSlope(sight, q, normal, point));
  let blur = gemmaEven * point / gemmaPixel(position);
  let steps = vec2f(dot(gemmaRamp, gemmaMoved(sight, q, gemmaAcross)), dot(gemmaRamp, gemmaMoved(sight, q, gemmaDown)));
  let most = vec2f(0.8 / max(blur, 1.0));
  gemmaRamp = clamp(steps, -most, most);
  gemmaEven = smoothstep(4.0, 10.0, blur);
  return open;
}`;

export const lighting = `${mirroring}
${cornered}
struct GemmaLamp {
  toward: vec3f, ambient: f32, color: vec3f, power: f32, origin: vec3f, local: f32, cone: f32, first: f32, count: f32, soft: f32,
}
@group(0) @binding(2) var<storage, read> gemmaLamps: array<GemmaLamp>;
fn gemmaSheen(t: GemmaThing, n: vec3f, l: vec3f, v: vec3f, color: vec3f, soft: f32) -> vec3f {
  let nl = clamp(dot(n, l), 0.0, 1.0);
  let nv = clamp(dot(n, v), 0.0001, 1.0);
  if (nl <= 0.0) { return vec3f(0); }
  let h = normalize(l + v);
  let nh = clamp(dot(n, h), 0.0, 1.0);
  let vh = clamp(dot(v, h), 0.0, 1.0);
  let a = min(1.0, length(vec2f(t.roughness * t.roughness, 0.2 * soft)));
  let d = nh * nh * (a * a - 1.0) + 1.0;
  let distribution = a * a / (d * d);
  let k = (t.roughness + 1.0) * (t.roughness + 1.0) / 8.0;
  let geometry = nl / mix(nl, 1.0, k) * nv / mix(nv, 1.0, k);
  let f0 = mix(vec3f(0.04), color, t.metal);
  let f = f0 + (1.0 - f0) * pow(1.0 - vh, 5.0);
  let diffuse = (1.0 - f) * color * (1.0 - t.metal);
  return diffuse * nl + distribution * geometry * f / (4.0 * nv);
}
var<private> gemmaFull = vec3f(0);
fn gemmaHeld(plain: vec3f, normal: vec3f, toward: vec3f) -> f32 {
  if (all(plain == normal)) { return 1.0; }
  let over = dot(plain, toward);
  if (over <= 0.0) { return 0.0; }
  let bend = min(1.0, dot(plain, normal));
  return 2.0 / (1.0 + sqrt(1.0 + min(1.0, 0.125 * (1.0 / (bend * bend) - 1.0)) * max(0.0, 1.0 / (over * over) - 1.0)));
}
fn gemmaLit(t: GemmaThing, position: vec3f, normal: vec3f, plain: vec3f, toEye: vec3f, color: vec3f, at: vec2f, stage: u32) -> vec3f {
  var sum = vec3f(0);
  if (stage == ${stages.whole}u) {
    gemmaAcross = dpdxFine(position);
    gemmaDown = dpdyFine(position);
  }
  for (var i = 0u; i < u32(gemmaView.count); i++) {
    let lamp = gemmaLamps[i];
    if (lamp.ambient > 0.0) {
      let open = mix(1.0, gemmaOpen, lamp.cone);
      var around = color * gemmaBounced(open, color);
      if (lamp.ambient > 1.0) { around = gemmaSurrounded(t, normal, toEye, color, open); }
      sum += lamp.color * lamp.power * around;
      if (gemmaBare) {
        if (lamp.ambient > 1.0) { around = gemmaSurrounded(t, normal, toEye, color, 1.0); } else { around = color; }
        gemmaFull += lamp.color * lamp.power * around;
      }
      continue;
    }
    var toward = lamp.toward;
    var power = lamp.power;
    var soft = lamp.soft;
    if (lamp.local > 0.0) {
      let ray = lamp.origin - position;
      let d2 = max(1e-2, dot(ray, ray));
      toward = ray * inverseSqrt(d2);
      soft *= inverseSqrt(d2);
      power /= d2;
      if (lamp.cone > -1.0) { power *= smoothstep(lamp.cone, mix(lamp.cone, 1.0, 0.15), dot(toward, lamp.toward)); }
    }
    power *= gemmaHeld(plain, normal, toward);
    let faces = dot(normal, toward) > 0.0;
    var open = 1.0;
    gemmaEven = 0.0;
    gemmaRamp = vec2f(0);
    if (stage == ${stages.again}u && i < 4u) { open = gemmaKept[i]; }
    else if (power > 0.0 && (faces || stage == ${stages.dots}u)) { open = gemmaVisible(u32(lamp.first), u32(lamp.count), position, plain, toward); }
    if (stage == ${stages.whole}u) { open = mix(open, gemmaSmoothed(open, at), gemmaEven); }
    if (i < 4u) { gemmaKept[i] = open; }
    if (!faces) { continue; }
    let own = lamp.color * power * gemmaSheen(t, normal, toward, toEye, color, soft);
    sum += open * own;
    if (gemmaBare) { gemmaFull += own; }
  }
  return sum;
}`;
