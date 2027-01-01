export interface Strip {
  readonly width: number; readonly side: number; readonly from: number; readonly to: number;
  readonly source: Uint32Array; readonly out: Float32Array; readonly left: Int32Array; readonly light: Float32Array;
}

addEventListener("message", ({ data }: MessageEvent<Strip>) => {
  const { width, side, from, to, source, out, left, light } = data, across = width / side, area = 255 * side * side;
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
  if (Atomics.sub(left, 0, 1) === 1) Atomics.notify(left, 0);
});
