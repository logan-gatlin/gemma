import { glance, instruments, texture, ui, type Picture, type Size, type Table } from "@gemma/core";
import { fromRecord } from "./pass.ts";
import { centered, coverage, level, stencil, type Channel } from "./pixels.ts";

const feed = { width: 92, height: 60 }, gap = 7, taps = 2;

export function levels(mask: Picture, frame: Size, settings: { readonly channel: Channel; readonly invert?: boolean }) {
  const view = glance(mask);
  if (!view) return null;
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

export function monitors({ outputs }: { readonly outputs: { readonly image: Picture | null } }, feeds: Table<Picture | null>, width = 211) {
  const screens = Object.entries(feeds).map(([input, picture]) => ui.ports(instruments.picturePanel(picture, { ...feed, fault: picture && instruments.faultOf(picture) }), { input }));
  const result = instruments.picturePanel(outputs.image, { width, height: 2 * feed.height + gap, sized: true });
  return ui.row([ui.column(screens, { gap }), ui.ports(result, { output: "image" })]);
}
