import { glance, light } from "@gemma/core";

const { ceil, max, min, sqrt } = Math;
export const bars = 64;

export function histogram(image) {
  const seen = glance(image);
  if (!seen) return null;
  const { width, height, data } = seen, step = ceil(sqrt(width * height / 1e4)), counts = new Float64Array(bars);
  for (let y = 0; y < height; y += step) for (let x = 0, at = 4 * y * width; x < width; x += step, at += 4 * step)
    counts[min(bars - 1, light.brightness(data[at], data[at + 1], data[at + 2]) * bars / 255 | 0)] += data[at + 3];
  const most = max(...counts);
  return most ? counts.map(count => sqrt(count / most)) : null;
}
