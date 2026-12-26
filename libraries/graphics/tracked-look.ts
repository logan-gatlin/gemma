import type { Picture, Size } from "@gemma/core";
import { clamp, light } from "@gemma/core/internal.ts";
import { columnOf } from "./pass.ts";
import type { Spot } from "./tracked-find.ts";

const { ceil, cos, max, min, sin } = Math, slack = 0.2;
const bytes = Uint8Array.from({ length: 256 }, (_, n) => n);
const halves = Uint8Array.from(new Float16Array(Uint16Array.from({ length: 65536 }, (_, n) => n).buffer), n => 255 * light.display(clamp(n || 0)) + 0.5);

export interface Look extends Size { readonly data: Uint8Array | Uint16Array; readonly levels: Uint8Array }

export function look(image: Picture): Look {
  const { width, height, format } = image.texture;
  if (format !== "rgba16f") return { width, height, data: columnOf(image, "rgba8"), levels: bytes };
  const { buffer, byteOffset, length } = columnOf(image, format);
  return { width, height, data: new Uint16Array(buffer, byteOffset, length), levels: halves };
}

export function sample({ width, height, data, levels }: Look, { x, y, size, turn = 0 }: Spot, pixels: number, { bare = false, low = 0 }: { readonly bare?: boolean; readonly low?: number } = {}) {
  const taps = max(1, min(2, ceil(size / pixels - slack))), wide = pixels * taps, step = size / wide, middle = (1 - wide) / 2;
  const out = new Float32Array(3 * pixels * pixels).fill(low), share = (1 - low) / (255 * taps * taps), right = width - 1, bottom = height - 1;
  const c = step * cos(turn), s = step * sin(turn);
  for (let row = 0; row < wide; row++) {
    let u = x + middle * c - (middle + row) * s, v = y + middle * s + (middle + row) * c, at = 3 * pixels * (row / taps | 0);
    for (let column = 0; column < pixels; column++, at += 3) {
      let red = 0, green = 0, blue = 0;
      for (let k = 0; k < taps; k++, u += c, v += s) {
        let i = u | 0, j = v | 0;
        if (i < 0 || j < 0 || i > right || j > bottom) {
          if (bare) continue;
          i = i < 0 ? 0 : i > right ? right : i;
          j = j < 0 ? 0 : j > bottom ? bottom : j;
        }
        const from = 4 * (j * width + i);
        red += levels[data[from]];
        green += levels[data[from + 1]];
        blue += levels[data[from + 2]];
      }
      out[at] += red * share;
      out[at + 1] += green * share;
      out[at + 2] += blue * share;
    }
  }
  return out;
}
