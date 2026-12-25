import { glance, gp, light } from "@gemma/core";

const { ceil, max, min, sqrt } = Math, { bytes } = light;
export const bars = 64;

const channels = ["Red", "Green", "Blue", "Alpha"];
export function histogram(image, channel = "All") {
  const one = channel === "Level" && !image.texture.format.startsWith("rgba"), seen = glance(image, one ? "r8" : "rgba8");
  if (!seen) return null;
  const { width, height, data } = seen, wide = one ? 1 : 4, part = channels.indexOf(channel), step = ceil(sqrt(width * height / 1e4)), counts = new Float64Array(bars);
  const level = one ? at => data[at] : part < 0 ? at => 255 * light.display(light.brightness(bytes[data[at]], bytes[data[at + 1]], bytes[data[at + 2]])) : at => data[at + part];
  for (let y = 0; y < height; y += step) for (let x = 0, at = wide * y * width; x < width; x += step, at += wide * step)
    counts[min(bars - 1, level(at) * bars / 255 | 0)] += one || part === 3 ? 1 : data[at + 3];
  const most = max(...counts);
  return most ? counts.map(count => sqrt(count / most)) : null;
}

export function skyline(counts, { x, y, w, h }) {
  const foot = y + h, tops = Array.from(counts, (level, i) => [x + (i + 0.5) * w / counts.length, foot - level * h]);
  return gp.trail([[x, foot], ...tops, [x + w, foot]], true);
}
