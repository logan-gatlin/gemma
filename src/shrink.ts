export interface Whole {
  readonly width: number; readonly height: number; readonly columns: number; readonly rows: number; readonly linear: boolean;
  readonly data: Uint8Array | Float16Array | Float32Array; readonly out: Uint8ClampedArray; readonly light: Float32Array; readonly shades: Uint8Array;
}

export function spans(length: number, count: number) {
  return Array.from({ length: count }, (_, i) => {
    const from = i * length, to = from + length, first = Math.floor(from / count), last = Math.ceil(to / count) - 1;
    return { first, last, left: (first + 1) * count - from, right: to - last * count };
  });
}

export function* shrink({ width, height, columns, rows, linear, data, out, light, shades }: Whole, from = 0, to = rows): Generator<void, void> {
  const across = spans(width, columns), down = spans(height, rows), area = width * height, steps = shades.length - 1, most = linear ? 1 : 255;
  const shade = (n: number) => shades[(n > 0 ? n < 1 ? n : 1 : 0) * steps + 0.5 | 0];
  let left = 4096;
  for (let row = from, i = 4 * from * columns; row < to; row++, yield) {
    const ys = down[row];
    for (const xs of across) {
      let r = 0, g = 0, b = 0, a = 0;
      for (let y = ys.first; y <= ys.last; y++) {
        if ((left -= xs.last - xs.first + 1) <= 0) { yield; left = 4096; }
        const h = y === ys.first ? ys.left : y === ys.last ? ys.right : rows;
        for (let x = xs.first; x <= xs.last; x++) {
          const at = 4 * (y * width + x), weight = h * (x === xs.first ? xs.left : x === xs.last ? xs.right : columns);
          const alpha = weight * data[at + 3];
          if (linear) {
            r += data[at] * weight;
            g += data[at + 1] * weight;
            b += data[at + 2] * weight;
          } else {
            r += light[data[at]] * alpha;
            g += light[data[at + 1]] * alpha;
            b += light[data[at + 2]] * alpha;
          }
          a += alpha;
        }
      }
      if (a > 0) {
        out[i] = shade(r / a);
        out[i + 1] = shade(g / a);
        out[i + 2] = shade(b / a);
        out[i + 3] = a / area * 255 / most;
      }
      i += 4;
    }
  }
}
