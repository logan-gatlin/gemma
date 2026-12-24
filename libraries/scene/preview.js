import { instruments } from "@gemma/core";
import { compute, pass } from "./pass.js";

const reduce = `fn draw(at: vec2f) -> vec4f {
  let count = settings.count;
  var sum = vec4f(0.0);
  for (var y = 0; y < i32(count); y++) {
    for (var x = 0; x < i32(count); x++) {
      let spot = at - 0.5 + (vec2f(f32(x), f32(y)) + 0.5) / count;
      sum += textureSampleLevel(image0, smoothly, spot / settings.size, 0.0);
    }
  }
  return sum / (count * count);
}`;

export function thumbnail(image, maxWidth, maxHeight) {
  const { width, height } = image.texture;
  const scale = Math.min(1, maxWidth / width, maxHeight / height);
  if (scale === 1) return image;
  const size = [width, height].map(n => Math.max(1, Math.round(n * scale)));
  return pass({ width: size[0], height: size[1], images: [image], code: reduce,
    settings: { size, count: Math.min(8, Math.ceil(1 / scale)) } });
}

const extrema = `@group(0) @binding(0) var<storage, read> far: f32;
@group(0) @binding(1) var limits: texture_storage_2d<r32float, write>;
@group(0) @binding(2) var depths: texture_2d<f32>;
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(limits)) || id.x % 2u != 0u) { return; }
  let start = vec2u(id.x * 8u, id.y * 16u);
  let end = min(start + 16u, textureDimensions(depths));
  var low = far;
  var high = 0.0;
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let d = textureLoad(depths, vec2u(x, y), 0).x;
      low = min(d, low);
      if (d < far) { high = max(d, high); }
    }
  }
  textureStore(limits, id.xy, vec4f(low));
  textureStore(limits, id.xy + vec2u(1u, 0u), vec4f(select(high, far, low == far)));
}`;

export function previews(far) {
  return {
    image: image => thumbnail(image, 544, 396),
    depth(depth) {
      const { width, height } = depth.texture;
      if (width * height < 4096) return depth;
      return compute({ width: Math.ceil(width / 16) * 2, height: Math.ceil(height / 16),
        code: extrema, images: [depth], buffers: [new Float32Array([far])], targets: { limits: "r32f" } }).limits;
    },
  };
}

export const panelView = image => thumbnail(image, ...instruments.picturePanel.room.map(n => 2 * n));
