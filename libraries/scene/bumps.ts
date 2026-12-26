import type { Picture } from "@gemma/core";
import { light, memo } from "@gemma/core/internal.ts";
import { alike, compute, holdsNumbers, toneOf } from "@gemma/graphics/pass.ts";

type Slot = Picture | typeof empty;
const empty = Object.freeze({}), middle = 128 / 255, scale = 64;
const isPicture = (slot: Slot): slot is Picture => "texture" in slot;
const colorOf = ({ texture: { format } }: Picture) => format === "r8" || holdsNumbers(format) ? "c.rgb" : "displayRGB(c.rgb / max(c.a, 1e-5))";

const reading = (name: string, i: number, tone: string, tiled = false) => `@group(0) @binding(${i + 1}) var ${name}Picture: texture_2d<f32>;
fn ${name}At(p: vec2i) -> vec3f {
  let size = vec2i(textureDimensions(${name}Picture));
  let c = textureLoad(${name}Picture, ${tiled ? "(p + size) % size" : "clamp(p, vec2i(0), size - 1)"}, 0);
  return vec3f(${tone});
}
fn ${name}(place: vec2f) -> vec3f {
  let at = place * vec2f(textureDimensions(${name}Picture)) - 0.5;
  let low = vec2i(floor(at));
  let part = at - floor(at);
  return mix(mix(${name}At(low), ${name}At(low + vec2i(1, 0)), part.x), mix(${name}At(low + vec2i(0, 1)), ${name}At(low + 1), part.x), part.y);
}`;
const merging = (images: readonly Picture[], fine: boolean, tools: string, value: string) => {
  const sizes = images.map(({ texture }) => texture), [format, target] = fine ? ["rgba16float", "rgba16f"] as const : ["rgba8unorm", "rgba8n"] as const;
  return compute({
    width: Math.max(...sizes.map(({ width }) => width)), height: Math.max(...sizes.map(({ height }) => height)), images, targets: { merged: target }, once: true,
    code: `${light.wgsl}
@group(0) @binding(0) var merged: texture_storage_2d<${format}, write>;
${tools}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(merged);
  if (any(id.xy >= size)) { return; }
  let place = (vec2f(id.xy) + 0.5) / vec2f(size);
  textureStore(merged, id.xy, ${value});
}`,
  }).merged;
};

const facing = `fn wayAt(place: vec2f) -> vec3f {
  let off = (255.0 * facing(place).xy - 128.0) / 127.0;
  let flat = off / max(1.0, length(off));
  return (127.0 * vec3f(flat, sqrt(1.0 - dot(flat, flat))) + 128.0) / 255.0;
}`;
const rising = (exact: boolean) => `fn high(place: vec2f, x: i32, y: i32) -> f32 {
  let size = vec2f(textureDimensions(risingPicture));
  return ${exact ? "risingAt(vec2i(place * size) + vec2i(x, y)).x" : "rising(place + vec2f(vec2i(x, y)) / size).x"};
}
fn slopeAt(place: vec2f) -> vec3f {
  let size = vec2f(textureDimensions(risingPicture));
  var rise = vec2f(0);
  for (var k = -1; k <= 1; k++) {
    rise += select(3.0, 10.0, k == 0) * vec2f(high(place, 1, k) - high(place, -1, k), high(place, k, -1) - high(place, k, 1));
  }
  let slope = rise / 32.0 * size / ${scale}.0;
  return vec3f(slope, dot(slope, slope));
}`;
function finely(normal: Slot, rough: Slot) {
  const images = [normal, rough].filter(isPicture);
  return merging(images, images.some(({ texture }) => texture.format.endsWith("f")), [
    isPicture(normal) ? reading("facing", 0, colorOf(normal)) + "\n" + facing : "", isPicture(rough) ? reading("rough", images.length - 1, toneOf(rough)) : "",
  ].join("\n"), `saturate(vec4f(${isPicture(normal) ? "wayAt(place)" : `vec2f(${middle}), 1.0`}, ${isPicture(rough) ? "rough(place).x" : "1.0"}))`);
}
const raised = (tiled: boolean) => (height: Slot, metal: Slot) => {
  const images = [height, metal].filter(isPicture), fine = isPicture(height);
  return merging(images, fine, [
    fine ? reading("rising", 0, toneOf(height), tiled) + "\n" + rising(!isPicture(metal) || alike(height, metal)) : "", isPicture(metal) ? reading("metal", images.length - 1, toneOf(metal)) : "",
  ].join("\n"), `vec4f(${fine ? "slopeAt(place)" : "vec3f(0)"}, ${isPicture(metal) ? "saturate(metal(place).x)" : "1.0"})`);
};
const paired = <T>(make: (one: Slot, two: Slot) => T) => {
  const known = memo((one: Slot) => memo((two: Slot) => isPicture(one) || isPicture(two) ? make(one, two) : null));
  return (one: Slot = empty, two: Slot = empty) => known(one)(two);
};
export const fineOf = paired(finely), [reliefOf, tiledReliefOf] = [false, true].map(tiled => paired(raised(tiled)));

export const bumping = (fine: number, relief: number) => `
@group(1) @binding(8) var gemmaFine: texture_2d<f32>;
@group(1) @binding(9) var gemmaRelief: texture_2d<f32>;
struct GemmaBump { normal: vec3f, rough: f32, metal: f32, loose: f32 }
fn gemmaBumped(p: GemmaPoint, plain: vec3f, toEye: vec3f, side: f32) -> GemmaBump {
  let t = gemmaThings[p.thing];
  let dx = dpdx(p.middle) * vec2f(1, -1);
  let dy = dpdy(p.middle) * vec2f(1, -1);
  let px = dpdx(p.position);
  let py = dpdy(p.position);
  let ux = dpdx(p.uv);
  let uy = dpdy(p.uv);
  var made = GemmaBump(plain, 1.0, 1.0, 0.0);
  var lean = vec3f(0);
  if (gemmaIs(p, ${fine}u)) {
    let fine = gemmaPainted(gemmaFine, p, p.uv, dx, dy);
    let way = (255.0 * fine.xyz - 128.0) / 127.0;
    let turn = sign(ux.x * uy.y - ux.y * uy.x);
    let along = turn * (uy.y * px - ux.y * py);
    let flat = along - dot(along, plain) * plain;
    let right = flat / max(length(flat), 1e-30);
    let up = cross(plain, right);
    lean = (way.x * right + way.y * sign(turn * dot(ux.x * py - uy.x * px, up)) * up) / max(way.z, 0.05);
    made.loose = 2.0 * max(0.0, 0.994 - length(way)) * gemmaMerged(gemmaFine, t, dx, dy);
    made.rough = fine.w;
  }
  if (gemmaIs(p, ${relief}u)) {
    let relief = gemmaPainted(gemmaRelief, p, p.uv, dx, dy);
    let one = cross(py, plain);
    let two = cross(plain, px);
    let area = dot(px, one);
    let rise = ${scale}.0 * t.rise / select(area, 1.0, area == 0.0);
    let right = rise * t.across * (ux.x * one + uy.x * two);
    let up = rise * t.down * (ux.y * one + uy.y * two);
    lean -= relief.x * right + relief.y * up;
    made.loose += 0.5 * max(0.0, 0.998 * relief.z - dot(relief.xy, relief.xy)) * (dot(right, right) + dot(up, up)) * gemmaMerged(gemmaRelief, t, dx, dy);
    made.metal = relief.w;
  }
  let bent = side * normalize(plain + lean);
  made.normal = normalize(bent + max(0.0, 0.05 - dot(bent, toEye)) * toEye);
  return made;
}
fn gemmaMerged(picture: texture_2d<f32>, t: GemmaThing, dx: vec2f, dy: vec2f) -> f32 {
  let cells = vec2f(t.across, t.down) * vec2f(textureDimensions(picture));
  return saturate(max(length(dx * cells), length(dy * cells)) - 1.0);
}`;
