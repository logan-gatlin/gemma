import type { Picture } from "@gemma/core";
import { light, memo } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { alike, compute, holdsNumbers, isPicture, kindOf, later, toneOf, tonesOf } from "@gemma/graphics/pass.ts";

type Slot = Picture | typeof empty;
export type Wrapping = boolean | "across";
const empty = Object.freeze({}), middle = 128 / 255, scale = 64;
const tints = ["c.rgb", "displayRGB(c.rgb / max(c.a, 1e-5))"], colorOf = (picture: Picture) => kindOf(picture) === "r8" || holdsNumbers(kindOf(picture)) ? tints[0] : tints[1];

const reading = (name: string, i: number, tone: string, tiled: Wrapping) => `@group(0) @binding(${i + 1}) var ${name}Picture: texture_2d<f32>;
fn ${name}At(p: vec2i) -> vec3f {
  let size = vec2i(textureDimensions(${name}Picture));
  let c = textureLoad(${name}Picture, ${tiled === "across" ? "vec2i((p.x + size.x) % size.x, clamp(p.y, 0, size.y - 1))" : tiled ? "(p + size) % size" : "clamp(p, vec2i(0), size - 1)"}, 0);
  return vec3f(${tone});
}
fn ${name}(place: vec2f) -> vec3f {
  let at = place * vec2f(textureDimensions(${name}Picture)) - 0.5;
  let low = vec2i(floor(at));
  let part = at - floor(at);
  return mix(mix(${name}At(low), ${name}At(low + vec2i(1, 0)), part.x), mix(${name}At(low + vec2i(0, 1)), ${name}At(low + 1), part.x), part.y);
}`;
const merging = (images: readonly Picture[], build: () => readonly [boolean, string]) => {
  const size = { width: Math.max(...images.map(p => p.width)), height: Math.max(...images.map(p => p.height)) };
  return later({ ...size, once: true }, images, () => {
    const [fine, code] = build();
    return compute({ ...size, images, code, targets: { merged: fine ? "rgba16f" : "rgba8n" }, once: true }).merged;
  });
};
const codeOf = (fine: boolean, tools: string, value: string) => `${light.wgsl}
@group(0) @binding(0) var merged: texture_storage_2d<${fine ? "rgba16float" : "rgba8unorm"}, write>;
${tools}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(merged);
  if (any(id.xy >= size)) { return; }
  let place = (vec2f(id.xy) + 0.5) / vec2f(size);
  textureStore(merged, id.xy, ${value});
}`;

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
type Tone = string | null;
const all = (tone: Tone, tones: readonly Tone[]) => tone ? tones : [null];
const fineCode = (tiled: Wrapping, fine: boolean, tint: Tone, tone: Tone) => codeOf(fine, [tint ? reading("facing", 0, tint, tiled) + "\n" + facing : "", tone ? reading("rough", tint ? 1 : 0, tone, tiled) : ""].join("\n"),
  `saturate(vec4f(${tint ? "wayAt(place)" : `vec2f(${middle}), 1.0`}, ${tone ? "rough(place).x" : "1.0"}))`);
const finely = (tiled: Wrapping) => (normal: Slot, rough: Slot) => {
  const images = [normal, rough].filter(isPicture);
  return merging(images, () => {
    const fine = images.some(image => kindOf(image).endsWith("f")), tint = isPicture(normal) ? colorOf(normal) : null, tone = isPicture(rough) ? toneOf(rough) : null;
    foresee(() => all(tint, tints).flatMap(tint => all(tone, tonesOf()).flatMap(tone => [true, false].map(fine => fineCode(tiled, fine, tint, tone)))));
    return [fine, fineCode(tiled, fine, tint, tone)];
  });
};
const raisedCode = (tiled: Wrapping, exact: boolean, high: Tone, tone: Tone) => codeOf(!!high, [high ? reading("rising", 0, high, tiled) + "\n" + rising(exact) : "", tone ? reading("metal", high ? 1 : 0, tone, tiled === "across" && tiled) : ""].join("\n"),
  `vec4f(${high ? "slopeAt(place)" : "vec3f(0)"}, ${tone ? "saturate(metal(place).x)" : "1.0"})`);
const raised = (tiled: Wrapping) => (height: Slot, metal: Slot) => {
  const images = [height, metal].filter(isPicture);
  return merging(images, () => {
    const high = isPicture(height) ? toneOf(height) : null, tone = isPicture(metal) ? toneOf(metal) : null;
    foresee(() => all(high, tonesOf()).flatMap(high => all(tone, tonesOf()).flatMap(tone => [true, false].map(exact => raisedCode(tiled, exact, high, tone)))));
    return [!!high, raisedCode(tiled, !isPicture(height) || !isPicture(metal) || alike(height, metal), high, tone)];
  });
};
const paired = <T>(make: (one: Slot, two: Slot) => T) => {
  const known = memo((one: Slot) => memo((two: Slot) => isPicture(one) || isPicture(two) ? make(one, two) : null));
  return (one: Slot = empty, two: Slot = empty) => known(one)(two);
};
const fine = paired(finely(false)), globeFine = paired(finely("across"));
const relief = paired(raised(false)), globeRelief = paired(raised("across")), tiledRelief = paired(raised(true));
export const fineOf = (wrap: Wrapping) => wrap === "across" ? globeFine : fine;
export const reliefOf = (wrap: Wrapping) => wrap === "across" ? globeRelief : wrap ? tiledRelief : relief;

export const bumping = (fine: number, relief: number) => `
@group(1) @binding(8) var gemmaFine: texture_2d<f32>;
@group(1) @binding(9) var gemmaRelief: texture_2d<f32>;
struct GemmaBump { normal: vec3f, rough: f32, metal: f32, loose: f32 }
fn gemmaBumped(p: GemmaPoint, plain: vec3f, toEye: vec3f, side: f32) -> GemmaBump {
  let t = gemmaThings[p.thing];
  let uv = gemmaUV(p, p.mapping);
  let middle = gemmaUV(p, p.middle);
  let dx = gemmaStep(p, dpdx(middle)) * vec2f(1, -1);
  let dy = gemmaStep(p, dpdy(middle)) * vec2f(1, -1);
  let px = dpdx(p.position);
  let py = dpdy(p.position);
  let ux = gemmaStep(p, dpdx(uv));
  let uy = gemmaStep(p, dpdy(uv));
  var made = GemmaBump(plain, 1.0, 1.0, 0.0);
  var lean = vec3f(0);
  if (gemmaIs(p, ${fine}u)) {
    let fine = gemmaPainted(gemmaFine, p, uv, dx, dy);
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
    let relief = gemmaPainted(gemmaRelief, p, uv, dx, dy);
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
