import { glance, type Picture, type Size, type Table } from "@gemma/core";
import { glanceAmong, texture } from "@gemma/core/internal.ts";
import { canvas, column, row, screen } from "@gemma/ui";
import { extent } from "./size.ts";
import { fromRecord } from "./pass.ts";
import { centered, coverage, level, stencil, type Channel } from "./pixels.ts";

const feed = { width: 92, height: 60 }, height = 2 * feed.height + 14, taps = 2;

export function sampled(image: Picture, count = 1) {
  try { return count > 1 ? glanceAmong(image, count) : glance(image); } catch { return undefined; }
}

export function levels(mask: Picture, frame: Size, settings: { readonly channel: Channel; readonly invert?: boolean }) {
  const view = sampled(mask);
  if (!view) return mask;
  const seen = stencil(mask, settings.channel, view);
  const scale = Math.min(1, 2 * feed.width / frame.width, 2 * feed.height / frame.height);
  const [width, height] = [frame.width, frame.height].map(n => Math.max(1, Math.round(n * scale)));
  const along = (count: number, full: number, size: number, small: number) => Int32Array.from({ length: taps * count }, (_, i) => {
    const at = (i + 0.5) * full / (taps * count) - centered(full, size);
    return at < 0 || at >= size ? -1 : Math.floor(at * small / size);
  });
  const across = along(width, frame.width, mask.width, seen.width), down = along(height, frame.height, mask.height, seen.height);
  const sums = new Float32Array(width * height), size = { width, height };
  down.forEach((row, y) => row < 0 || across.forEach((column, x) => {
    if (column >= 0) sums[Math.floor(y / taps) * width + Math.floor(x / taps)] += level(seen, row * seen.width + column);
  }));
  const small = { ...size, stride: 1, first: 0, data: Uint8Array.from(sums, sum => sum / taps ** 2 + 0.5) };
  return fromRecord(texture(), { ...size, data: coverage(small, size, settings) });
}

export function monitors(image: Picture | null | undefined, feeds: Table<Picture | undefined>, width = 211) {
  const inputs = Object.entries(feeds).map(([input, value]) => screen(value, feed).ports({ input }));
  return row(column(...inputs), canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    p.show(image, 5, 5, width - 10, height - 24);
    if (image) p.show(extent(image), 8, height - 18, width - 16, 15, { color: "quiet", align: "end", size: 12 });
  }).ports({ output: "image" }));
}
