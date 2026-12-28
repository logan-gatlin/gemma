import type { Format, Picture, Size } from "@gemma/core";
import { light } from "@gemma/core/internal.ts";
import { corner } from "./corner.ts";
import { foresee } from "./foresee.ts";
import { computeColumns, fits, passes, widest, type Column } from "./pass.ts";

const encode = `${light.wgsl}
@group(0) @binding(0) var<uniform> settings: vec4f;
@group(0) @binding(1) var image: texture_2d<f32>;
struct Blocks { used: atomic<u32>, exact: atomic<u32>, data: array<u32> }
@group(0) @binding(2) var<storage, read_write> blocks: Blocks;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  let size = textureDimensions(image);
  let grid = (size + 3u) / 4u;
  let count = grid.x * grid.y;
  if (i >= count) { return; }
  let origin = 4u * vec2u(i % grid.x, i / grid.x);
  let film = settings.y > 0.0;
  let tolerance = settings.x - select(0.0, 0.125, film);
  let interval = 2.0 * settings.x - select(0.0, 1.0, film);
  var samples: array<vec4f, 16>;
  var a = 0u;
  var b = 0u;
  var mask = 0u;
  var literal = false;
  var low = vec3f(255.0);
  var high = vec3f();
  for (var k = 0u; k < 16u; k++) {
    let p = min(origin + vec2u(k % 4u, k / 4u), size - 1u);
    let c = textureLoad(image, p, 0);
    if (c.a != 1.0 || !all(c.rgb >= vec3f()) || !all(c.rgb <= vec3f(1.0))) {
      atomicStore(&blocks.exact, 1u);
      return;
    }
    let rgb = select(round(displayRGB(c.rgb) * 255.0), c.rgb * 255.0, film);
    low = min(low, rgb);
    high = max(high, rgb);
    samples[k] = vec4f(rgb / 255.0, 1.0);
    let code = pack4x8unorm(vec4f(round(rgb / interval) * (interval / 255.0), 0.0));
    if (k == 0u) { a = code; }
    if (code != a) {
      if (mask == 0u) { b = code; }
      if (code != b) { literal = true; }
      mask |= 1u << k;
    }
  }
  let start = ceil(high - tolerance);
  let end = floor(low + tolerance);
  if (all(start <= end)) {
    let gridSize = max(1.0, interval - 2.0);
    let middle = round((low + high) * (0.5 / gridSize)) * gridSize;
    blocks.data[i * 2u] = pack4x8unorm(vec4f(clamp(middle, start, end) / 255.0, 0.0));
    blocks.data[i * 2u + 1u] = 0u;
    return;
  }
  if (literal) {
    let stride = select(1u, 2u, film);
    let offset = 2u * count + atomicAdd(&blocks.used, 16u * stride);
    if (offset + 16u * stride > arrayLength(&blocks.data)) { return; }
    blocks.data[i * 2u] = 0x01000000u;
    blocks.data[i * 2u + 1u] = offset;
    for (var k = 0u; k < 16u; k++) {
      let index = offset + k * stride;
      if (film) {
        blocks.data[index] = pack2x16float(samples[k].rg);
        blocks.data[index + 1u] = pack2x16float(samples[k].ba);
      } else {
        blocks.data[index] = pack4x8unorm(samples[k]);
      }
    }
    return;
  }
  blocks.data[i * 2u] = a | (mask << 24u);
  blocks.data[i * 2u + 1u] = b | ((mask >> 8u) << 24u);
}`;

const decode = `${corner}${light.wgsl}
@group(0) @binding(0) var<uniform> settings: vec4f;
@group(0) @binding(2) var<storage, read> data: array<u32>;
@fragment fn gemmaPixel(@builtin(position) at: vec4f) -> @location(0) vec4f {
  let p = vec2u(at.xy);
  let i = 2u * ((p.y / 4u) * u32(settings.x) + p.x / 4u);
  let k = (p.y % 4u) * 4u + p.x % 4u;
  let a = data[i];
  let b = data[i + 1u];
  let film = settings.y > 0.0;
  if ((a & 0x01000000u) != 0u) {
    if (film) { return vec4f(unpack2x16float(data[b + 2u*k]), unpack2x16float(data[b + 2u*k + 1u])); }
    return vec4f(linearRGB(unpack4x8unorm(data[b + k]).rgb), 1.0);
  }
  let mask = (a >> 24u) | ((b >> 24u) << 8u);
  let rgb = unpack4x8unorm(select(a, b, (mask & (1u << k)) != 0u)).rgb;
  return vec4f(select(linearRGB(rgb), rgb, film), 1.0);
}`;
foresee(() => [encode, decode]);

export const video = new WeakSet<Picture>();
const maxChannelError = 4;
const pending = new WeakMap<Picture, Map<number, Column | Uint8Array | false>>();
const count = ({ width, height }: Size) => Math.ceil(width / 4) * Math.ceil(height / 4);

export function compress(image: Picture, format: Format, enlist: (desk: Column["desk"]) => void, level: number) {
  if (format !== "rgba8" && !video.has(image)) return;
  const error = Math.min(maxChannelError, level);
  const blocks = count(image), length = 2 + blocks * (format === "rgba8" ? 8 : 14), groups = Math.ceil(blocks / 64);
  if (blocks < 256 || groups > 65535 || !fits(length) || Math.max(image.width, image.height) > widest()) return;
  let jobs = pending.get(image);
  if (!jobs) pending.set(image, jobs = new Map());
  let column = jobs.get(error);
  if (column === false) return;
  if (column instanceof Uint8Array) return column;
  if (!column) {
    const numbers = Float32Array.of(error, Number(format === "rgba16f"), 0, 0);
    column = computeColumns({ code: encode, numbers, images: [image], groups, columns: { blocks: length } }).blocks;
    enlist(column.desk);
    jobs.set(error, column);
  }
  if (!column.isRead) return null;
  const { buffer, byteOffset } = column.read();
  const [used, exact] = new Uint32Array(buffer, byteOffset, 2);
  const words = blocks * 2 + used;
  if (exact || words + 2 > length) {
    jobs.set(error, false);
    return;
  }
  const bytes = new Uint8Array(buffer, byteOffset + 8, words * 4).slice();
  jobs.set(error, bytes);
  return bytes;
}

export function expand({ width, height, format }: Size & { readonly format: Format }, blocks: Uint8Array) {
  const film = format === "rgba16f", grid = Math.ceil(width / 4), words = count({ width, height }) * 2;
  if (format !== "rgba8" && !film || blocks.byteLength < words * 4 || blocks.byteLength % 4) throw Error("Incomplete picture");
  const lists = [new Float32Array(blocks.buffer, blocks.byteOffset, blocks.byteLength / 4)];
  try {
    if (fits(lists[0].length) && Math.max(width, height) <= widest()) {
      const numbers = Float32Array.of(grid, Number(film), 0, 0);
      return passes({ width, height, format, numbers, images: [], lists, code: () => decode }).image;
    }
  } catch {}
  const data = new Uint32Array(blocks.buffer, blocks.byteOffset, lists[0].length);
  const pixels = film ? new Float16Array(width * height * 4) : new Uint8Array(width * height * 4);
  const raw = new Uint32Array(pixels.buffer);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) {
    const i = 2 * ((y >> 2) * grid + (x >> 2)), k = (y % 4) * 4 + x % 4, j = y * width + x;
    const a = data[i], b = data[i + 1];
    if (a & 0x01000000) {
      if (film) {
        raw[2 * j] = data[b + 2 * k];
        raw[2 * j + 1] = data[b + 2 * k + 1];
      } else raw[j] = data[b + k];
    } else {
      const mask = (a >>> 24) | ((b >>> 24) << 8), color = mask & (1 << k) ? b : a;
      if (film) {
        for (let c = 0; c < 3; c++) pixels[4 * j + c] = ((color >>> (8 * c)) & 255) / 255;
        pixels[4 * j + 3] = 1;
      } else raw[j] = color | 0xff000000;
    }
  }
  return pixels;
}
