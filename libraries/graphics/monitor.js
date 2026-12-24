import { createTexture, glance, instruments, readBuffer, ui } from "@gemma/core";
import { centered, coverage, level, stencil } from "./pixels.js";

const feed = { width: 92, height: 60 }, gap = 7, taps = 2;

export const pixels = (image, format = "rgba8") => ({ ...image.texture, format, data: readBuffer(image, format) });

export function levels(mask, frame, settings) {
  const seen = stencil(mask, settings.channel, glance);
  if (!seen) return null;
  const scale = Math.min(1, 2 * feed.width / frame.width, 2 * feed.height / frame.height);
  const [width, height] = [frame.width, frame.height].map(n => Math.max(1, Math.round(n * scale)));
  const along = (count, full, size, small) => Int32Array.from({ length: taps * count }, (_, i) => {
    const at = (i + 0.5) * full / (taps * count) - centered(full, size);
    return at < 0 || at >= size ? -1 : Math.floor(at * small / size);
  });
  const across = along(width, frame.width, mask.texture.width, seen.width), down = along(height, frame.height, mask.texture.height, seen.height);
  const sums = new Float32Array(width * height), size = { width, height, format: "r8" };
  down.forEach((row, y) => row < 0 || across.forEach((column, x) => {
    if (column >= 0) sums[Math.floor(y / taps) * width + Math.floor(x / taps)] += level(seen, row * seen.width + column);
  }));
  const small = { ...size, stride: 1, first: 0, data: Uint8Array.from(sums, sum => sum / taps ** 2 + 0.5) };
  return createTexture(size, coverage(small, size, { ...settings, feather: settings.feather * scale }));
}

export function monitors({ ports, output }, feeds) {
  const screens = Object.entries(feeds).map(([input, picture]) => ui.ports(instruments.picturePanel(picture, "—", feed), { input }));
  const result = instruments.picturePanel(output("image"), instruments.lacking(ports) ?? "—", { width: 211, height: 2 * feed.height + gap, sized: true });
  return ui.row([ui.column(screens, { gap }), ui.ports(result, { output: "image" })]);
}
