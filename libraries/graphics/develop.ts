import { texture, type Picture, type Size, type Table, type Vector2 } from "@gemma/core";
import { video } from "./blocks.ts";
import { inverse, product, toXyz, type Corners } from "./matrices.ts";
import { fromRecord, order } from "./pass.ts";
import { pass } from "./shading.ts";

export interface Plane { readonly start: number; readonly row: number; readonly step: number; readonly shift: number; readonly depth: number; readonly across: number; readonly down: number }
export interface Exposed extends Size {
  readonly aspect: number; readonly turn: number; readonly parts: readonly Plane[]; readonly alpha: boolean | number; readonly full: boolean | number;
  readonly matrix: string; readonly primaries: string; readonly curve: string; readonly siting: Vector2;
}
const weights: Table<Vector2> = {
  bt709: [0.2126, 0.0722], smpte170m: [0.299, 0.114], bt470bg: [0.299, 0.114], fcc: [0.3, 0.11],
  smpte240m: [0.212, 0.087], bt2020nc: [0.2627, 0.0593], bt2020c: [0.2627, 0.0593],
};
const corners: Table<Corners>  = {
  smpte170m: [[0.63, 0.34], [0.31, 0.595], [0.155, 0.07]], smpte240m: [[0.63, 0.34], [0.31, 0.595], [0.155, 0.07]],
  bt470bg: [[0.64, 0.33], [0.29, 0.6], [0.15, 0.06]], bt709: [[0.64, 0.33], [0.3, 0.6], [0.15, 0.06]],
  smpte432: [[0.68, 0.32], [0.265, 0.69], [0.15, 0.06]], bt2020: [[0.708, 0.292], [0.17, 0.797], [0.131, 0.046]],
};
const white: Vector2 = [0.3127, 0.329];
const curves: Table<number> = { linear: 1, smpte2084: 2, "arib-std-b67": 3 };

const gamuts = new Map<string, ReturnType<typeof product>>();
function gamut(name: string) {
  let made = gamuts.get(name);
  if (!made) gamuts.set(name, made = product(inverse(toXyz(corners.bt709, white)), toXyz(corners[name], white)));
  return made;
}

const code = `input stored: texture;
input film: vec2f;
input siting: vec2f;
input turn: f32;
input colors: f32;
input alpha: bool;
input full: bool;
input mixed: bool;
input curve: f32;
input weights: vec2f;
input starts: array<vec2f>;
input strides: array<vec2f>;
input bits: array<vec2f>;
input grids: array<vec2f>;
input gamut: array<vec3f>;
fn byteAt(i: u32) -> u32 {
  return u32(textureLoad(stored, vec2u(i % 8192u, i / 8192u), 0).r * 255.0 + 0.5);
}
fn read(k: u32, x: i32, y: i32) -> f32 {
  let start = vec2u(starts[k]);
  let stride = vec2u(strides[k]);
  let kind = vec2u(bits[k]);
  let i = start.x * 8192u + start.y + u32(y) * stride.x + u32(x) * stride.y;
  var held = byteAt(i);
  if (kind.x + kind.y > 8u) { held |= byteAt(i + 1u) << 8u; }
  return f32((held >> kind.x) & ((1u << kind.y) - 1u));
}
fn part(k: u32, spot: vec2f) -> f32 {
  let step = exp2(grids[k]);
  let most = vec2i(ceil(film / step)) - 1;
  let at = (spot - 0.5 - siting * (step - 1.0)) / step;
  let near = vec2i(floor(at + 0.001));
  let rest = max(at - vec2f(near), vec2f(0.0));
  let a = clamp(near, vec2i(0), most);
  let first = read(k, a.x, a.y);
  if (all(rest < vec2f(0.01))) { return first; }
  let b = clamp(near + 1, vec2i(0), most);
  return mix(mix(first, read(k, b.x, a.y), rest.x), mix(read(k, a.x, b.y), read(k, b.x, b.y), rest.x), rest.y);
}
fn whole(k: u32, spot: vec2f) -> f32 {
  return part(k, spot) / (exp2(bits[k].y) - 1.0);
}
fn perceived(c: vec3f) -> vec3f {
  let p = pow(max(c, vec3f(0.0)), vec3f(1.0 / 78.84375));
  return pow(max(p - 0.8359375, vec3f(0.0)) / (18.8515625 - 18.6875 * p), vec3f(1.0 / 0.1593017578125)) * 10000.0 / 203.0;
}
fn broadcast(c: vec3f) -> vec3f {
  let scene = select((exp((c - 0.55991073) / 0.17883277) + 0.28466892) / 12.0, c * c / 3.0, c <= vec3f(0.5));
  return scene * pow(max(dot(scene, vec3f(0.2627, 0.678, 0.0593)), 1e-6), 0.2) * 1000.0 / 203.0;
}
fn draw(at: vec2f) -> vec4f {
  let uv = at / size;
  let turned = array(uv, vec2f(uv.y, 1.0 - uv.x), 1.0 - uv, vec2f(1.0 - uv.y, uv.x));
  let spot = turned[u32(turn)] * film;
  let count = u32(colors);
  var c = vec3f(whole(0u, spot));
  if (mixed) {
    let unit = exp2(bits[0].y - 8.0);
    let most = exp2(bits[0].y) - 1.0;
    let scale = select(vec4f(16.0, 219.0, 128.0, 224.0) * unit, vec4f(0.0, most, 128.0 * unit, most), full);
    let light = (part(0u, spot) - scale.x) / scale.y;
    let tint = select(vec2f(0.0), (vec2f(part(1u, spot), part(2u, spot)) - scale.z) / scale.w, count == 3u);
    let red = light + 2.0 * (1.0 - weights.x) * tint.y;
    let blue = light + 2.0 * (1.0 - weights.y) * tint.x;
    c = vec3f(red, (light - weights.x * red - weights.y * blue) / (1.0 - weights.x - weights.y), blue);
  } else if (count == 3u) {
    c = vec3f(c.r, whole(1u, spot), whole(2u, spot));
  }
  var shine = linearRGB(c);
  switch u32(curve) {
    case 1u: { shine = c; }
    case 2u: { shine = perceived(c); }
    case 3u: { shine = broadcast(c); }
    default: {}
  }
  shine = max(vec3f(dot(shine, gamut[0]), dot(shine, gamut[1]), dot(shine, gamut[2])), vec3f(0.0));
  let a = select(1.0, whole(count, spot), alpha);
  return vec4f(shine * a, a);
}`;

export function sizeOf({ width, height, aspect, turn }: Pick<Exposed, "width" | "height" | "aspect" | "turn">) {
  const size = [Math.max(1, Math.round(width * aspect)), height];
  return turn % 2 ? size.reverse() : size;
}

function factsOf(film: Exposed) {
  const { width, height, turn, parts, alpha, full, matrix, primaries, curve, siting } = film;
  const mixed = matrix !== "gbr";
  const each = (row: (plane: Plane) => Vector2) => parts.map(row);
  return {
    film: [width, height], siting, turn, colors: parts.length - Number(alpha),
    alpha: !!alpha, full: !!full, mixed, curve: curves[curve] ?? 0,
    weights: weights[matrix] ?? weights[height < 720 ? "smpte170m" : "bt709"],
    starts: each(({ start }) => [Math.floor(start / 8192), start % 8192]), strides: each(({ row, step }) => [row, step]),
    bits: each(({ shift, depth }) => [shift, depth]), grids: each(({ across, down }) => [across, down]),
    gamut: gamut(corners[primaries] ? primaries : "bt709"),
  };
}

export function develop(film: Exposed, picture: Picture) {
  const image = pass(code, { size: sizeOf(film), stored: picture, ...factsOf(film) }).image;
  if (!film.alpha && !curves[film.curve] && film.parts.length === 3 && film.parts.every(part => part.depth <= 8)) video.add(image);
  return image;
}

let warm = false;
export function warmUp() {
  if (warm) return;
  warm = true;
  const part = { start: 0, row: 1, step: 1, shift: 0, depth: 8, across: 0, down: 0 }, dot = { width: 1, height: 1 };
  const film = { ...dot, aspect: 1, turn: 0, parts: [part], alpha: false, full: true, matrix: "bt709", primaries: "bt709", curve: "bt709", siting: [0, 0.5] as Vector2 };
  order(develop(film, fromRecord(texture(), { ...dot, data: new Uint8Array(4) })));
}
