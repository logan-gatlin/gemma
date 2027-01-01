import { inTurn, viewTypes } from "./view-code.ts";
import { light } from "@gemma/core/internal.ts";
import { lighting, shadowing, shares, stages, steep } from "./lighting.ts";
import { breadth } from "./dots.ts";
import { bumping } from "./bumps.ts";
import { lining } from "./line-code.ts";
import { real, row, threeOf } from "./on-card.ts";
import { finest, marks } from "./things.ts";
import { structOf, type Program } from "@gemma/graphics/program.ts";

const tiny = 3, whole = "0.999", taps = "array<vec2f, 4>(vec2f(-0.125, -0.375), vec2f(0.375, -0.125), vec2f(-0.375, 0.125), vec2f(0.125, 0.375))";

const past = `@group(1) @binding(2) var<storage, read> gemmaPast: array<f32>;
@group(1) @binding(3) var<storage, read> gemmaFrom: array<f32>;
fn gemmaShifted(way: mat3x3f, now: vec3f, was: vec3f, copy: u32) -> vec4f {
  let from_ = gemmaFrom[copy];
  if (from_ < 0) { return vec4f(0); }
  let k = ${row}u * u32(from_);
  return vec4f(way * (mat3x3f(${[0, 4, 8].map(at => threeOf("gemmaPast", `k + ${at}u`)).join(", ")}) * was + ${threeOf("gemmaPast", "k + 12u")} - now), 1);
}
fn gemmaDrifted(way: mat3x3f, now: vec3f, copy: u32) -> vec4f {
  let from_ = gemmaFrom[copy];
  if (from_ < 0) { return vec4f(0); }
  return vec4f(way * (${threeOf("gemmaPast", "3u * u32(from_)")} - now), 1);
}`;

const placing = (least: string | number, fine: string | number, shifts = false, corners = false) => `
override gemmaCurved: bool = false;
override gemmaBare: bool = false;
override gemmaBumpy: bool = false;
${viewTypes}
struct GemmaSpot { x: vec3f, opacity: f32, y: vec3f, z: vec3f, origin: vec3f, color: vec4f }
@group(0) @binding(0) var<uniform> gemmaView: GemmaView;
@group(0) @binding(1) var<storage, read> gemmaThings: array<GemmaThing>;
@group(0) @binding(4) var gemmaSmooth: sampler;
@group(0) @binding(7) var gemmaTiled: sampler;
@group(1) @binding(0) var gemmaArt: texture_2d<f32>;
@group(1) @binding(1) var<storage, read> gemmaSpots: array<GemmaSpot>;
@group(1) @binding(10) var gemmaWrapped: sampler;
struct GemmaPoint {
  @builtin(position) @invariant at: vec4f,
  @location(0) @interpolate(perspective, centroid) position: vec3f,
  @location(1) @interpolate(perspective, centroid) normal: vec3f,
  @location(2) @interpolate(perspective, centroid) mapping: vec3f,
  @location(3) @interpolate(perspective, centroid) color: vec4f,
  @location(4) middle: vec3f,
  @location(5) @interpolate(flat) thing: u32,
  @location(6) @interpolate(flat) face: u32,
  @location(7) @interpolate(flat) hidden: u32,
  @location(8) @interpolate(flat) radius: f32,
  @location(9) @interpolate(flat) copy: u32,${shifts ? "\n  @location(10) shift: vec4f," : corners ? "\n  @location(10) bary: vec2f," : ""}
}
struct GemmaForm {
  position: vec3f, normal: vec3f, plain: vec3f, toEye: vec3f, core: vec3f, radius: f32, small: f32, rough: f32, metal: f32, loose: f32, depth: f32, flat: f32, ways: mat4x3f, color: vec4f, uv: vec2f, at: vec2f, face: u32, thing: u32,
}
${shifts ? past : ""}
fn gemmaMarked(t: GemmaThing, mark: u32) -> bool { return (u32(t.marks) & mark) != 0u; }
@vertex fn gemmaPlace(${corners ? "@builtin(vertex_index) vertex: u32, " : ""}@builtin(instance_index) index: u32, @location(0) position: vec3f, @location(1) normal: vec3f, @location(2) uv: vec2f,
    @location(3) face: f32, @location(4) color: vec4f, @location(5) thing: u32) -> GemmaPoint {
  let t = gemmaThings[thing];
  let copy = min(index, arrayLength(&gemmaSpots) - 1u);
  let spot = gemmaSpots[copy];
  let way = mat3x3f(t.x, t.y, t.z);
  let axes = way * mat3x3f(spot.x, spot.y, spot.z);
  let origin = way * spot.origin + t.origin;
  let p = axes * position + origin;
  let sides = mat3x3f(cross(axes[1], axes[2]), cross(axes[2], axes[0]), cross(axes[0], axes[1]));
  let n = sides * normal;
  let paint = min(vec3f(1), t.tint.rgb * linearRGB(max(vec3f(0), mix(color.rgb, spot.color.rgb, spot.color.a))));
  let rows = transpose(gemmaView.matrix);
  let ahead = rows[3] - rows[2];
  let closed = gemmaMarked(t, ${marks.closed}u) && dot(ahead, vec4f(axes * t.middle + origin, 1)) >= dot(abs(ahead.xyz * axes), t.reach);
  var mapping = vec3f(uv, 0);
  if (gemmaMarked(t, ${marks.globe}u)) {
    let a = (uv - 0.5) * vec2f(${2 * Math.PI}, ${Math.PI});
    mapping = vec3f(sin(a.x) * cos(a.y), sin(a.y), cos(a.x) * cos(a.y));
  }
  return GemmaPoint(gemmaView.matrix * vec4f(p, 1), p, n / max(length(n), 1e-30), mapping, vec4f(paint, t.tint.a * spot.opacity * saturate(color.a)),
    mapping, thing, u32(face), select(0u, select(1u, 2u, dot(axes[0], sides[0]) < 0.0), closed), 0.0, copy${shifts ? ", gemmaShifted(way, mat3x3f(spot.x, spot.y, spot.z) * position + spot.origin, normal, copy)" : corners ? ", array<vec2f, 3>(vec2f(0), vec2f(1, 0), vec2f(0, 1))[vertex % 3u]" : ""});
}
fn gemmaRight() -> vec3f {
  let m = gemmaView.matrix;
  return vec3f(m[0].x, m[1].x, m[2].x) + 2.0 * gemmaView.shift.x * gemmaView.forward;
}
fn gemmaUp() -> vec3f {
  let m = gemmaView.matrix;
  return vec3f(m[0].y, m[1].y, m[2].y) + 2.0 * gemmaView.shift.y * gemmaView.forward;
}
fn gemmaPixel(p: vec3f) -> f32 {
  return 2.0 * (gemmaView.matrix * vec4f(p, 1)).w / (length(gemmaRight()) * gemmaView.size.x);
}
fn gemmaBroad(wide: f32, share: f32, p: vec3f) -> f32 { return select(0.0, max(wide, share * gemmaView.least * gemmaPixel(p)), wide > 0.0); }
fn gemmaTurned(v: vec2f) -> vec3f { return normalize(gemmaRight()) * v.x + normalize(gemmaUp()) * v.y; }
fn gemmaToEye(p: vec3f) -> vec3f { return select(-gemmaView.forward, normalize(-p), gemmaView.perspective > 0.0); }
${real}
@vertex fn gemmaDot(@builtin(vertex_index) index: u32, @builtin(instance_index) copy: u32, @location(0) spot: vec3f, @location(3) scale: f32, @location(4) color: vec4f, @location(5) thing: u32) -> GemmaPoint {
  let t = gemmaThings[thing];
  let middle = mat3x3f(t.x, t.y, t.z) * spot + t.origin;
  let pixel = gemmaPixel(middle);
  let own = gemmaBroad(${breadth} * scale * sqrt(length(cross(t.x, t.y))), 1.0, middle);
  let fine = own < ${fine} * pixel;
  let width = select(max(own, ${least} * pixel), 4.0 * pixel, fine);
  let corner = select(index, 6u - index, index > 2u);
  let uv = vec2f(f32(corner & 1u), f32(corner >> 1u));
  let side = gemmaTurned(2.0 * uv - 1.0);
  let p = middle + 0.5 * width * side;
  let paint = min(vec3f(1), t.tint.rgb * linearRGB(max(vec3f(0), color.rgb)));
  let there = own > 0.0 && gemmaReal(spot);
  return GemmaPoint(select(vec4f(0, 0, 2, 1), gemmaView.matrix * vec4f(p, 1), there), p, select(-gemmaView.forward, side, !gemmaMarked(t, ${marks.art}u)), vec3f(uv, 0), vec4f(paint, t.tint.a * color.a),
    vec3f(uv, 0), thing, 0u, select(0u, ${tiny}u, fine), 0.5 * own, copy${shifts ? ", gemmaDrifted(mat3x3f(t.x, t.y, t.z), spot, copy)" : corners ? ", vec2f(0)" : ""});
}
fn gemmaIs(p: GemmaPoint, mark: u32) -> bool { return gemmaMarked(gemmaThings[p.thing], mark); }
fn gemmaBall(p: GemmaPoint) -> bool { return gemmaCurved && p.radius > 0.0 && !gemmaIs(p, ${marks.art}u); }
fn gemmaBulge(p: GemmaPoint) -> f32 { return select(0.0, sqrt(max(0.0, 1.0 - dot(p.normal, p.normal))), gemmaBall(p)); }
fn gemmaDepth(p: GemmaPoint) -> f32 {
  return clamp(dot(p.position, gemmaView.forward) - gemmaBulge(p) * p.radius, gemmaView.near, gemmaView.far);
}
fn gemmaUV(p: GemmaPoint, mapping: vec3f) -> vec2f {
  if (!gemmaIs(p, ${marks.globe}u)) { return mapping.xy; }
  return 0.5 + vec2f(atan2(mapping.x, mapping.z), atan2(mapping.y, length(mapping.xz))) / vec2f(${2 * Math.PI}, ${Math.PI});
}
fn gemmaDelta(globe: bool, delta: vec2f) -> vec2f {
  return select(delta, vec2f(delta.x - round(delta.x), delta.y), globe);
}
fn gemmaStep(p: GemmaPoint, delta: vec2f) -> vec2f {
  return gemmaDelta(gemmaIs(p, ${marks.globe}u), delta);
}
fn gemmaSample(picture: texture_2d<f32>, how: sampler, globe: bool, at: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
  if (globe) {
    let size = vec2f(textureDimensions(picture));
    let x = size * dx;
    let y = size * dy;
    let square = max(dot(x, x), dot(y, y));
    if (square <= 1.0 || abs(x.x * y.y - x.y * y.x) >= 0.999 * square) {
      return textureSampleLevel(picture, how, at, 0.5 * log2(max(1.0, square)));
    }
  }
  return textureSampleGrad(picture, how, at, dx, dy);
}
fn gemmaPainted(picture: texture_2d<f32>, p: GemmaPoint, uv: vec2f, dx: vec2f, dy: vec2f) -> vec4f {
  let t = gemmaThings[p.thing];
  let many = vec2f(t.across, t.down);
  var at = vec2f(uv.x * many.x, 1.0 - uv.y * many.y);
  let globe = gemmaMarked(t, ${marks.globe}u);
  var share = 0.0;
  if (globe && many.y != 1.0) {
    let v = uv.y * abs(many.y);
    let last = max(0.0, ceil(abs(many.y)) - 1.0);
    let row = v - clamp(floor(v), 0.0, last);
    at.y = select(1.0 - row, row, many.y < 0.0);
    let join = round(v);
    if (join > 0 && join <= last) {
      let pixel = max(1.0 / f32(textureDimensions(picture).y), abs(many.y) * max(abs(dx.y), abs(dy.y)));
      share = 0.5 - abs(v - join) / pixel;
    }
  }
  let color = gemmaSample(picture, gemmaWrapped, globe, at, many * dx, many * dy);
  if (share <= 0.0) { return color; }
  at.y = select(0.0, 1.0, at.y < 0.5);
  return mix(color, gemmaSample(picture, gemmaWrapped, globe, at, many * dx, many * dy), share);
}
fn gemmaLook(p: GemmaPoint) -> vec4f {
  let middle = gemmaUV(p, p.middle);
  let dx = gemmaStep(p, dpdx(middle)) * vec2f(1, -1);
  let dy = gemmaStep(p, dpdy(middle)) * vec2f(1, -1);
  return select(vec4f(1), gemmaPainted(gemmaArt, p, gemmaUV(p, p.mapping), dx, dy), gemmaIs(p, ${marks.art}u));
}
fn gemmaHoles(p: GemmaPoint) -> u32 {
  let ball = gemmaBall(p);
  if (p.hidden == ${tiny}u || !(ball || gemmaIs(p, ${marks.art}u))) { return 15u; }
  let middle = gemmaUV(p, p.middle);
  let dx = gemmaStep(p, dpdx(middle));
  let dy = gemmaStep(p, dpdy(middle));
  let taps = ${taps};
  var mask = 0u;
  for (var k = 0u; k < 4u; k++) {
    let at = middle + taps[k].x * dx + taps[k].y * dy;
    if (ball) { mask |= select(0u, 1u << k, distance(at, vec2f(0.5)) <= 0.5); }
    else { mask |= select(0u, 1u << k, gemmaPainted(gemmaArt, p, at, dx * vec2f(1, -1), dy * vec2f(1, -1)).a >= 0.5); }
  }
  return mask;
}
fn gemmaWithin(p: GemmaPoint) -> bool { return !gemmaBall(p) || distance(p.middle.xy, vec2f(0.5)) <= 0.5; }
fn gemmaSolid(p: GemmaPoint) -> bool {
  return gemmaWithin(p) && p.color.a >= ${whole} && gemmaLook(p).a >= select(0.5, ${whole}, gemmaIs(p, ${marks.soft}u));
}
`;

export const casting = `diagnostic(off, derivative_uniformity);
${light.wgsl}
${placing("0.0", "0.0")}
${lining("1.0", "0.0")}
@fragment fn gemmaCast(p: GemmaPoint) { if (!gemmaSolid(p)) { discard; } }
@fragment fn gemmaVeil(p: GemmaPoint, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let art = gemmaLook(p).a;
  let a = p.color.a * select(step(0.5, art), art, gemmaIs(p, ${marks.soft}u));
  if (a <= 0.0 || a >= ${whole} || !gemmaWithin(p) || p.hidden == select(1u, 2u, front)) { discard; }
  return vec4f(a);
}
@fragment fn gemmaCastLine(l: GemmaLine) -> @builtin(frag_depth) f32 {
  let form = gemmaTube(l, true);
  if (!gemmaCovers(l.pixel, l.ends, l.radii, 0.0) || form.color.a < ${whole}) { discard; }
  return gemmaSeen(form.core).z;
}
struct GemmaThrown { @location(0) color: vec4f, @builtin(frag_depth) z: f32 }
@fragment fn gemmaVeilLine(l: GemmaLine) -> GemmaThrown {
  let form = gemmaTube(l, true);
  let a = form.color.a;
  if (a <= 0.0 || a >= ${whole} || !gemmaCovers(l.pixel, l.ends, l.radii, 0.0) || !gemmaOwns(l, l.pixel, 0.0)) { discard; }
  return GemmaThrown(vec4f(a), gemmaSeen(form.core).z);
}`;

export const packing = `@group(0) @binding(0) var fronts: texture_depth_2d;
@group(0) @binding(1) var throughs: texture_2d<f32>;
@fragment fn gather(@builtin(position) at: vec4f) -> @builtin(frag_depth) f32 {
  let through = textureLoad(throughs, vec2u(at.xy), 0).r;
  if (through > 0.998) { return 0.0; }
  let told = min(${shares}, -${steep} * log2(max(1e-9, through)));
  return bitcast<f32>((bitcast<u32>(min(0.99999, textureLoad(fronts, vec2u(at.xy), 0))) & ~${shares}u) | u32(told + 0.5));
}`;

export const measuring = `diagnostic(off, derivative_uniformity);
${light.wgsl}
${placing("1.4143", "0.0")}
${lining("1.0", "0.0")}
struct GemmaMeasure { @location(0) depth: vec4f, @location(1) id: vec4f }
fn gemmaMeasured(depth: f32, thing: u32) -> GemmaMeasure { return GemmaMeasure(vec4f(depth), vec4f(gemmaThings[thing].id)); }
@fragment fn gemmaMeasure(p: GemmaPoint) -> GemmaMeasure { return gemmaMeasured(gemmaDepth(p), p.thing); }
@fragment fn gemmaMeasureCut(p: GemmaPoint) -> GemmaMeasure {
  if (!gemmaSolid(p)) { discard; }
  return gemmaMeasured(gemmaDepth(p), p.thing);
}
struct GemmaDeep { @location(0) depth: vec4f, @location(1) id: vec4f, @builtin(frag_depth) z: f32 }
@fragment fn gemmaMeasureLine(l: GemmaLine) -> GemmaDeep {
  let form = gemmaTube(l, true);
  let z = gemmaSeen(form.position).z;
  if (!gemmaCovers(l.pixel, l.ends, l.radii, 0.0) || form.color.a < ${whole} || z > 1.0) { discard; }
  let told = gemmaMeasured(form.depth, l.thing);
  return GemmaDeep(told.depth, told.id, z);
}`;

export const shifting = `diagnostic(off, derivative_uniformity);
${light.wgsl}
${placing("1.4143", "0.0", true)}
@fragment fn gemmaShift(p: GemmaPoint) -> @location(0) vec4f { return p.shift; }
@fragment fn gemmaShiftCut(p: GemmaPoint) -> @location(0) vec4f {
  if (!gemmaSolid(p)) { discard; }
  return p.shift;
}`;

export const picking = `diagnostic(off, derivative_uniformity);
${light.wgsl}
${placing("1.4143", "0.0")}
${lining("1.4143", "0.0")}
struct GemmaPick { @location(0) depth: vec4f, @location(1) which: vec4f }
fn gemmaPicked(depth: f32, thing: u32, copy: u32) -> GemmaPick { return GemmaPick(vec4f(depth), vec4f(gemmaThings[thing].id, f32(copy), 0, 0)); }
@fragment fn gemmaPick(p: GemmaPoint) -> GemmaPick { return gemmaPicked(gemmaDepth(p), p.thing, p.copy); }
@fragment fn gemmaPickCut(p: GemmaPoint) -> GemmaPick {
  let art = gemmaLook(p).a;
  if (!gemmaWithin(p) || p.color.a * art <= 0.0 || (art < 0.5 && !gemmaIs(p, ${marks.soft}u))) { discard; }
  return gemmaPicked(gemmaDepth(p), p.thing, p.copy);
}
struct GemmaPickLine { @location(0) depth: vec4f, @location(1) which: vec4f, @builtin(frag_depth) z: f32 }
@fragment fn gemmaPickLine(l: GemmaLine) -> GemmaPickLine {
  let form = gemmaTube(l, true);
  let z = gemmaSeen(form.position).z;
  if (!gemmaCovers(l.pixel, l.ends, l.radii, 0.0) || form.color.a <= 0.0 || z > 1.0) { discard; }
  let told = gemmaPicked(form.depth, l.thing, l.row);
  return GemmaPickLine(told.depth, told.which, z);
}`;

export const landmarks = `diagnostic(off, derivative_uniformity);
${light.wgsl}
${placing("1.4143", "0.0", false, true)}
${lining("1.4143", "0.0")}
struct GemmaHit {
  @location(0) depth: f32, @location(1) which: vec2f, @location(2) slope: vec2f, @location(3) corner: vec2f,
}
fn gemmaHit(p: GemmaPoint) -> GemmaHit {
  let z = gemmaDepth(p);
  let slope = vec2f(dpdx(z), dpdy(z));
  let dx = dpdx(p.bary);
  let dy = dpdy(p.bary);
  let det = dx.x * dy.y - dy.x * dx.y;
  var corner = vec2f(-1);
  if (det != 0.0) {
    let screen = mat2x2f(dy.y, -dx.y, -dy.x, dx.x) * (1.0 / det);
    let a = -(screen * p.bary);
    let b = a + screen[0];
    let c = a + screen[1];
    let ab = select(a, b, dot(b, b) < dot(a, a));
    corner = p.at.xy + select(ab, c, dot(c, c) < dot(ab, ab));
  }
  return GemmaHit(z, vec2f(gemmaThings[p.thing].id, f32(p.copy)), slope, corner);
}
@fragment fn gemmaPick(p: GemmaPoint) -> GemmaHit { return gemmaHit(p); }
@fragment fn gemmaPickCut(p: GemmaPoint) -> GemmaHit {
  let art = gemmaLook(p).a;
  if (!gemmaWithin(p) || p.color.a * art <= 0.0 || (art < 0.5 && !gemmaIs(p, ${marks.soft}u))) { discard; }
  return gemmaHit(p);
}
struct GemmaLineHit {
  @location(0) depth: f32, @location(1) which: vec2f, @location(2) slope: vec2f, @location(3) corner: vec2f, @builtin(frag_depth) z: f32,
}
@fragment fn gemmaPickLine(l: GemmaLine) -> GemmaLineHit {
  let form = gemmaTube(l, true);
  let z = gemmaSeen(form.position).z;
  if (!gemmaCovers(l.pixel, l.ends, l.radii, 0.0) || form.color.a <= 0.0 || z > 1.0) { discard; }
  return GemmaLineHit(form.depth, vec2f(gemmaThings[l.thing].id, f32(l.row)), vec2f(0), vec2f(-1), z);
}`;

export const shading = ({ code, fields }: Program) => `diagnostic(off, derivative_uniformity);
${code}
${structOf("GemmaSettings", fields)}
@group(2) @binding(0) var<uniform> gemmaSettings: GemmaSettings;
${light.wgsl}
${placing("0.0", finest)}
${lining("0.0", finest)}
${shadowing}
${lighting}
${bumping(marks.fine, marks.relief)}
fn gemmaFacing(normal: vec3f, toEye: vec3f) -> vec2f {
  let right = normalize(cross(gemmaUp(), toEye));
  return vec2f(dot(normal, right), dot(normal, cross(toEye, right)));
}
fn gemmaFormOf(p: GemmaPoint, front: bool) -> GemmaForm {
  let toEye = gemmaToEye(p.position);
  let ball = gemmaBall(p);
  let bulge = gemmaBulge(p);
  var form: GemmaForm;
  form.small = select(0.0, 1.0 - smoothstep(2.0, 4.0, 2.0 * p.radius / gemmaPixel(p.position)), ball);
  if (gemmaCurved && form.small > 0.0) {
    for (var k = 0u; k < 4u; k++) { form.ways[k] = gemmaTurned(vec2f(f32(k & 1u), f32(k >> 1u)) - 0.5) + 0.7071 * toEye; }
  }
  let out = mix(p.normal + bulge * toEye, toEye, form.small);
  let side = select(-1.0, 1.0, front);
  form.plain = out / max(length(out), 1e-30) * side;
  form.normal = form.plain;
  if (gemmaBumpy) {
    let bump = gemmaBumped(p, side * form.plain, toEye, side);
    form.normal = bump.normal;
    form.rough = bump.rough;
    form.metal = bump.metal;
    form.loose = bump.loose;
  }
  form.position = p.position + bulge * p.radius * toEye;
  form.core = p.position - p.radius * p.normal;
  form.toEye = toEye;
  form.radius = p.radius;
  form.depth = gemmaDepth(p);
  form.flat = dot(p.position, gemmaView.forward);
  form.color = p.color;
  form.uv = gemmaUV(p, p.mapping);
  form.at = p.at.xy + gemmaView.corner;
  form.face = p.face;
  form.thing = p.thing;
  return form;
}
fn gemmaShade(f: GemmaForm, art: vec4f, stage: u32) -> vec3f {
  gemmaScatter(f.at);
  gemmaOpen = gemmaOpened(f.at, f.flat, gemmaPixel(f.position));
  gemmaBegin();
  var t = gemmaThings[f.thing];
  gemmaGlobe = gemmaMarked(t, ${marks.globe}u);
  if (gemmaBumpy) {
    t.roughness = sqrt(sqrt(min(1.0, pow(max(0.045, t.roughness * f.rough), 4.0) + f.loose)));
    t.metal *= f.metal;
  }
  let color = f.color.rgb * art.rgb / max(art.a, 1e-5);
  let small = gemmaCurved && f.small > 0.0;
  var lit = gemmaLit(t, f.position, f.normal, f.plain, f.toEye, color, f.at, select(stage, ${stages.dots}u, small));
  if (small) {
    var sum = vec3f(0);
    for (var k = 0u; k < 4u; k++) { sum += gemmaLit(t, f.core + f.radius * f.ways[k], f.ways[k], f.ways[k], f.toEye, color, f.at, ${stages.again}u); }
    lit = mix(lit, sum / 4.0, f.small);
  }
  let rgb = shade(Surface(lit, color, f.normal, f.toEye, gemmaFacing(f.normal, f.toEye), f.position + gemmaView.eye, f.depth, f.uv, f.at, f.face, u32(t.id)));
  return clamp(rgb, vec3f(-65504), vec3f(65504));
}
@fragment fn gemmaPaint(p: GemmaPoint, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  return vec4f(gemmaShade(gemmaFormOf(p, front), vec4f(1), ${stages.whole}u), 1);
}
@fragment fn gemmaPaintShadow(p: GemmaPoint, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let f = gemmaFormOf(p, front);
  gemmaScatter(f.at);
  gemmaOpen = gemmaOpened(f.at, f.flat, gemmaPixel(f.position));
  let lit = gemmaLit(gemmaThings[f.thing], f.position, f.normal, f.plain, f.toEye, vec3f(0.18), f.at, ${stages.whole}u);
  let open = select(vec3f(1), lit / max(gemmaFull, vec3f(1e-6)), gemmaFull > vec3f(0));
  let least = min(open.r, min(open.g, open.b));
  return vec4f(open - least, 1.0 - least) * p.color.a;
}
struct GemmaCut { @location(0) color: vec4f, @builtin(sample_mask) mask: u32 }
fn gemmaCovered(p: GemmaPoint, art: vec4f) -> u32 {
  let soft = gemmaIs(p, ${marks.soft}u);
  let mask = select(gemmaHoles(p), 15u, soft);
  return select(mask, 0u, p.color.a < ${whole} || p.hidden == ${tiny}u || (soft && art.a < ${whole}));
}
@fragment fn gemmaAheadCut(p: GemmaPoint) -> @builtin(sample_mask) u32 { return gemmaCovered(p, gemmaLook(p)); }
@fragment fn gemmaPaintCut(p: GemmaPoint, @builtin(front_facing) front: bool) -> GemmaCut {
  let art = gemmaLook(p);
  let mask = gemmaCovered(p, art);
  if (mask == 0u) { discard; }
  return GemmaCut(vec4f(gemmaShade(gemmaFormOf(p, front), art, ${stages.whole}u), 1), mask);
}
fn gemmaTaps(l: GemmaLine, whole: bool) -> u32 {
  let taps = ${taps};
  var mask = 0u;
  for (var k = 0u; k < 4u; k++) {
    let at = l.pixel + taps[k];
    mask |= select(0u, 1u << k, gemmaCovers(at, l.ends, l.radii, 0.0) && (whole || gemmaOwns(l, at, 0.0)));
  }
  return mask;
}
struct GemmaLined { @location(0) color: vec4f, @builtin(sample_mask) mask: u32, @builtin(frag_depth) z: f32 }
@fragment fn gemmaPaintLine(l: GemmaLine) -> GemmaLined {
  let mask = gemmaTaps(l, true);
  let form = gemmaTube(l, true);
  let z = gemmaSeen(form.position).z;
  if (l.fine == 1u || mask == 0u || form.color.a < ${whole} || z > 1.0) { discard; }
  return GemmaLined(vec4f(gemmaShade(form, vec4f(1), ${stages.whole}u), 1), mask, z);
}
struct GemmaVeil { color: vec2u, depth: f32, next: u32 }
struct GemmaSheer { a: f32, taps: u32, art: vec4f }
struct GemmaFine { a: f32, taps: u32, at: vec4f, form: GemmaForm }
@group(3) @binding(0) var<storage, read_write> gemmaHeads: array<atomic<u32>>;
@group(3) @binding(1) var<storage, read_write> gemmaVeils: array<GemmaVeil>;
@group(3) @binding(2) var gemmaFloor: texture_depth_multisampled_2d;
fn gemmaAbove(at: vec4f, slope: vec2f, covered: u32) -> u32 {
  let taps = ${taps};
  var seen = covered;
  for (var k = 0u; k < 4u; k++) {
    if (at.z + dot(slope, taps[k]) <= textureLoad(gemmaFloor, vec2u(at.xy), k)) { seen &= ~(1u << k); }
  }
  return seen;
}
fn gemmaStack(at: vec4f, color: vec4f, seen: u32) {
  let i = atomicAdd(&gemmaHeads[0], 1u);
  if (i >= arrayLength(&gemmaVeils)) { return; }
  let next = atomicExchange(&gemmaHeads[1u + u32(at.y) * u32(gemmaView.size.x) + u32(at.x)], i + 1u);
  gemmaVeils[i] = GemmaVeil(vec2u(pack2x16float(color.rg), pack2x16float(color.ba)), at.z, next | (seen << 28u));
}
fn gemmaSheerOf(p: GemmaPoint, front: bool) -> GemmaSheer {
  let art = gemmaLook(p);
  let holes = gemmaHoles(p);
  let soft = gemmaIs(p, ${marks.soft}u);
  let fine = p.hidden == ${tiny}u;
  let wide = 2.0 * p.radius / gemmaPixel(p.position);
  let near = clamp(vec2f(0.5 * wide + 0.5) - abs(4.0 * p.middle.xy - 2.0), vec2f(0), vec2f(min(1.0, wide)));
  let a = p.color.a * select(1.0, art.a, soft || fine) * select(1.0, 0.7854 * near.x * near.y, fine);
  gemmaOwn = min(${whole}, p.color.a * select(1.0, art.a, soft));
  return GemmaSheer(select(a, 0.0, a >= ${whole} || p.hidden == select(1u, 2u, front)), select(holes, 15u, soft), art);
}
fn gemmaFineOf(l: GemmaLine) -> GemmaFine {
  let fine = l.fine == 1u;
  let along = gemmaAlong(l.pixel, l.ends, l.radii);
  let near = gemmaThin(l, 2.0 * mix(l.radii.x, l.radii.y, along)) * f32(fine && gemmaOwns(l, l.pixel, 1.0));
  let form = gemmaTube(l, false);
  let at = vec4f(l.at.xy, gemmaSeen(form.position).zz);
  let a = form.color.a * select(1.0, near, fine);
  gemmaOwn = min(${whole}, form.color.a);
  return GemmaFine(select(a, 0.0, (a >= ${whole} && !fine) || at.z > 1.0), select(gemmaTaps(l, false), 15u, fine), at, form);
}
@fragment fn gemmaLay(p: GemmaPoint, @builtin(front_facing) front: bool, @builtin(sample_mask) covered: u32) {
  let slope = vec2f(dpdx(p.at.z), dpdy(p.at.z));
  let sheer = gemmaSheerOf(p, front);
  if (sheer.a <= 0.0) { return; }
  let seen = gemmaAbove(p.at, slope, covered & sheer.taps);
  if (seen == 0u) { return; }
  gemmaStack(p.at, vec4f(gemmaShade(gemmaFormOf(p, front), sheer.art, ${stages.apart}u), 1) * sheer.a, seen);
}
@fragment fn gemmaLayLine(l: GemmaLine, @builtin(sample_mask) covered: u32) {
  let fine = gemmaFineOf(l);
  if (fine.a <= 0.0) { return; }
  let seen = gemmaAbove(fine.at, vec2f(0), covered & fine.taps);
  if (seen == 0u) { return; }
  gemmaStack(fine.at, vec4f(gemmaShade(fine.form, vec4f(1), ${stages.apart}u), 1) * fine.a, seen);
}
struct GemmaBlend { @location(0) color: vec4f, @builtin(frag_depth) z: f32 }
${inTurn(3)}
fn gemmaPeeled(at: vec4f, a: f32, taps: u32) -> f32 {
  if (a <= 0.0 || taps == 0u || !gemmaInTurn(at) || at.z <= textureLoad(gemmaUnder, vec2u(at.xy), 0)) { discard; }
  return at.z;
}
@fragment fn gemmaPeel(p: GemmaPoint, @builtin(front_facing) front: bool) -> @builtin(frag_depth) f32 {
  let sheer = gemmaSheerOf(p, front);
  return gemmaPeeled(p.at, sheer.a, sheer.taps);
}
@fragment fn gemmaPeelLine(l: GemmaLine) -> @builtin(frag_depth) f32 {
  let fine = gemmaFineOf(l);
  return gemmaPeeled(fine.at, fine.a, fine.taps);
}
@fragment fn gemmaBlend(p: GemmaPoint, @builtin(front_facing) front: bool) -> @location(0) vec4f {
  let sheer = gemmaSheerOf(p, front);
  let form = gemmaFormOf(p, front);
  if (sheer.a <= 0.0 || sheer.taps == 0u || !gemmaInTurn(p.at)) { discard; }
  return vec4f(gemmaShade(form, sheer.art, ${stages.apart}u), 1) * sheer.a * f32(countOneBits(sheer.taps)) / 4.0;
}
@fragment fn gemmaBlendLine(l: GemmaLine) -> GemmaBlend {
  let fine = gemmaFineOf(l);
  if (fine.a <= 0.0 || fine.taps == 0u || !gemmaInTurn(fine.at)) { discard; }
  return GemmaBlend(vec4f(gemmaShade(fine.form, vec4f(1), ${stages.apart}u), 1) * fine.a * f32(countOneBits(fine.taps)) / 4.0, fine.at.z);
}`;

export const gather = `struct Veil { color: vec2u, depth: f32, next: u32 }
struct Laid { @location(0) color: vec4f, @builtin(frag_depth) depth: f32, @builtin(sample_mask) seen: u32 }
@group(0) @binding(0) var<uniform> wide: u32;
@group(0) @binding(1) var<storage, read> heads: array<u32>;
@group(0) @binding(2) var<storage, read> veils: array<Veil>;
@group(0) @binding(3) var under: texture_depth_multisampled_2d;
struct Seen { all: u32, any: u32, depths: f32 }
struct Pick { veil: Veil, at: u32 }
fn closer(a: Pick, b: Pick) -> bool {
  if (a.at == 0u || b.at == 0u) { return a.at != 0u; }
  if (a.veil.depth != b.veil.depth) { return a.veil.depth > b.veil.depth; }
  if (a.veil.color.x != b.veil.color.x) { return a.veil.color.x > b.veil.color.x; }
  if (a.veil.color.y != b.veil.color.y) { return a.veil.color.y > b.veil.color.y; }
  if (a.veil.next >> 28u != b.veil.next >> 28u) { return a.veil.next >> 28u > b.veil.next >> 28u; }
  return a.at > b.at;
}
fn firstOf(at: vec4f) -> u32 { return heads[1u + u32(at.y) * wide + u32(at.x)] & 0xfffffffu; }
fn seenBy(first: u32) -> Seen {
  var seen = Seen(15u, 0u, 0.0);
  var link = first;
  while (link != 0u) {
    let veil = veils[link - 1u];
    let taps = veil.next >> 28u;
    link = veil.next & 0xfffffffu;
    seen = Seen(seen.all & taps, seen.any | taps, seen.depths + veil.depth);
  }
  return seen;
}
fn stacked(first: u32, seen: u32) -> vec4f {
  var c = vec4f(0);
  var last = Pick();
  for (var round = 0u; round < 8u; round++) {
    var near = array<Pick, 4>();
    var link = first;
    while (link != 0u) {
      var one = Pick(veils[link - 1u], link);
      link = one.veil.next & 0xfffffffu;
      if (((one.veil.next >> 28u) & seen) == 0u || (last.at != 0u && !closer(last, one))) { continue; }
      for (var k = 0u; k < 4u; k++) {
        if (closer(one, near[k])) {
          let was = near[k];
          near[k] = one;
          one = was;
        }
      }
    }
${[0, 1, 2, 3].map(k => `    if (near[${k}].at == 0u || c.a >= ${whole}) { return c; }
    c += (1.0 - c.a) * vec4f(unpack2x16float(near[${k}].veil.color.x), unpack2x16float(near[${k}].veil.color.y));`).join("\n")}
    last = near[3];
  }
  var rest = vec4f(0);
  var clear = 1.0;
  var link = first;
  while (link != 0u) {
    let one = Pick(veils[link - 1u], link);
    link = one.veil.next & 0xfffffffu;
    if (((one.veil.next >> 28u) & seen) == 0u || !closer(last, one)) { continue; }
    let color = vec4f(unpack2x16float(one.veil.color.x), unpack2x16float(one.veil.color.y));
    rest += color;
    clear *= 1.0 - color.a;
  }
  return c + (1.0 - c.a) * (1.0 - clear) * rest / max(rest.a, 1e-6);
}
@fragment fn gather(@builtin(position) at: vec4f) -> Laid {
  let first = firstOf(at);
  let seen = seenBy(first);
  if (seen.any == 0u) { discard; }
  if (seen.all != seen.any) { return Laid(vec4f(0), 1.0, seen.any); }
  var depths = seen.depths;
  for (var k = 0u; k < 4u; k++) { depths += 0.25 * textureLoad(under, vec2u(at.xy), k); }
  return Laid(stacked(first, seen.any), min(depths / 64.0, 0.9999999), seen.any);
}
@fragment fn gatherEach(@builtin(position) at: vec4f, @builtin(sample_index) k: u32) -> @location(0) vec4f {
  return stacked(firstOf(at), 1u << k);
}`;
