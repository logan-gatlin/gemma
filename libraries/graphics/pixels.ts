import type { Format, Glance, Picture, Size } from "@gemma/core";

export const centered = (frame: number, size: number) => Math.trunc((frame - size) / 2);

export const laid = `fn laid(picture: texture_2d<f32>, at: vec2f) -> vec4f {
  let own = vec2f(textureDimensions(picture));
  let p = floor(at) - trunc((size - own) / 2.0);
  if (any(p < vec2f(0)) || any(p >= own)) { return vec4f(0); }
  return textureLoad(picture, vec2i(p), 0);
}`;

function overlap(frame: Size, picture: Size) {
  const left = centered(frame.width, picture.width), top = centered(frame.height, picture.height);
  return {
    left, top,
    x0: Math.max(0, left), x1: Math.min(frame.width, left + picture.width),
    y0: Math.max(0, top), y1: Math.min(frame.height, top + picture.height),
  };
}

export const channels = ["Alpha", "Luminance"] as const;
export type Channel = typeof channels[number];
type Seen = Pick<Glance<Format>, "width" | "height" | "data">;
interface Stencil extends Size { readonly data: ArrayLike<number>; readonly stride: number; readonly first: number }

export function stencil<S extends Seen | null>(picture: Picture, channel: Channel, read: (picture: Picture, format: "rgba8" | "r8") => S) {
  const alpha = channel === "Alpha" && picture.texture.format.startsWith("rgba"), seen = read(picture, alpha ? "rgba8" : "r8");
  return seen && { ...seen, stride: alpha ? 4 : 1, first: alpha ? 3 : 0 };
}

export const level = ({ data, stride, first }: Pick<Stencil, "data" | "stride" | "first">, i: number) => data[stride * i + first];

export function coverage(mask: Stencil, frame: Size, { invert = false }: { readonly invert?: boolean } = {}) {
  const { width, height } = frame, flip = invert ? 255 : 0;
  const { left, top, x0, x1, y0, y1 } = overlap(frame, mask), out = new Uint8Array(width * height);
  if (flip) out.fill(flip);
  for (let y = y0; y < y1; y++) {
    let i = y * width + x0, j = (y - top) * mask.width + x0 - left;
    for (let x = x0; x < x1; x++, i++, j++) out[i] = level(mask, j) ^ flip;
  }
  return out;
}
