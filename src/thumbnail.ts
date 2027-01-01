import { shrink, type Whole } from "./shrink.ts";

interface Base { readonly width: number; readonly side: number; readonly source: Uint32Array; readonly out: Float32Array; readonly light: Float32Array }
interface Small extends Omit<Whole, "data"> { readonly buffer: SharedArrayBuffer; readonly at: number }
export type Work = (Base | Small) & { readonly left: Int32Array };
interface Strip { readonly from: number; readonly to: number }

function reduce({ width, side, from, to, source, out, light }: Base & Strip) {
  const across = width / side, area = 255 * side * side;
  for (let y = from, i = 4 * from * across; y < to; y++) {
    for (let x = 0; x < across; x++) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let row = 0, p = (y * width + x) * side; row < side; row++, p += width) {
        for (let j = p; j < p + side; j++) {
          const word = source[j], alpha = word >>> 24;
          r += light[word & 255] * alpha;
          g += light[word >>> 8 & 255] * alpha;
          b += light[word >>> 16 & 255] * alpha;
          a += alpha;
        }
      }
      out[i++] = r / area;
      out[i++] = g / area;
      out[i++] = b / area;
      out[i++] = a / area;
    }
  }
}

addEventListener("message", ({ data }: MessageEvent<Work & Strip>) => {
  if ("side" in data) reduce(data);
  else {
    const { buffer, at, from, to, ...whole } = data, count = 4 * whole.width * whole.height;
    shrink({ ...whole, data: whole.linear ? new Float16Array(buffer, at, count) : new Uint8Array(buffer, at, count) }, from, to).forEach(() => {});
  }
  const { left } = data;
  if (Atomics.sub(left, 0, 1) > 1) return;
  Atomics.store(left, 1, 1);
  Atomics.notify(left, 0);
  Atomics.notify(left, 1);
});
