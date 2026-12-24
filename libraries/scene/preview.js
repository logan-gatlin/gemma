import { createTexture, readBuffer } from "@gemma/core";
import { compute } from "@gemma/graphics/pass.js";

const most = 256;
const extrema = `@group(0) @binding(0) var<storage, read> far: f32;
@group(0) @binding(1) var limits: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var depths: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(depths);
  let count = textureDimensions(limits) / vec2u(2u, 1u);
  if (any(id.xy >= count)) { return; }
  let start = id.xy * size / count;
  let end = (id.xy + 1u) * size / count;
  var low = far;
  var high = 0.0;
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let d = textureLoad(depths, vec2u(x, y), 0).x;
      low = min(d, low);
      if (d < far) { high = max(d, high); }
    }
  }
  textureStore(limits, id.xy * vec2u(2u, 1u), vec4f(low));
  textureStore(limits, id.xy * vec2u(2u, 1u) + vec2u(1u, 0u), vec4f(select(high, far, low == far)));
}`;

function extremes(depth, far, size) {
  const none = Math.fround(far);
  let low = none, high = 0;
  for (const n of readBuffer(depth, "r32f")) {
    if (n < low) low = n;
    if (n < none && n > high) high = n;
  }
  const limits = new Float32Array(size.width * size.height).fill(none);
  if (low < none) limits.set([low, high]);
  return { limits: createTexture({ ...size, format: "r32f" }, limits) };
}

export const previews = far => ({
  depth(depth) {
    const [width, height] = [depth.texture.width, depth.texture.height].map(n => Math.min(most, Math.ceil(n / 16)));
    const size = { width: 2 * width, height };
    return compute({ ...size, code: extrema, images: [depth], buffers: [new Float32Array([far])], targets: { limits: "r32f" },
      fallback: { names: ["limits"], draw: () => extremes(depth, far, size) } }).limits;
  },
});
