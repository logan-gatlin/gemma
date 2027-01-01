import { gp, type Picture, type Vector2 } from "@gemma/core";
import { light } from "@gemma/core/internal.ts";
import { sampled } from "./monitor.ts";
import { holdsNumbers, kindOf, pixelsAs } from "./pass.ts";

const { ceil, floor, hypot, max, min, sqrt } = Math, { bytes } = light;
export const bars = 64;

const channels = ["Red", "Green", "Blue", "Alpha"];
const edges = Float64Array.from({ length: bars }, (_, i) => light.linear(i / bars));
const steps = 4096, bins = new Uint8Array(steps + 1);
edges.forEach((edge, i) => bins.fill(i, ceil(edge * steps)));

function brightness(r: number, g: number, b: number) {
  const n = light.brightness(bytes[r], bytes[g], bytes[b]), bin = bins[n * steps | 0];
  return bin + 1 < bars && n >= edges[bin + 1] ? bin + 1 : bin;
}

const heights = (counts: Float64Array) => {
  const most = max(...counts);
  return most ? counts.map(count => sqrt(count / most)) : null;
};

export function histogram(image: Picture, channel = "All") {
  const one = channel === "Level" && !kindOf(image).startsWith("rgba"), seen = sampled(image);
  if (!seen) return null;
  const data = pixelsAs(seen, one ? "r8" : "rgba8"), wide = one ? 1 : 4, part = channels.indexOf(channel), counts = new Float64Array(bars);
  for (let at = 0; at < data.length; at += wide) {
    const bin = !one && part < 0 ? brightness(data[at], data[at + 1], data[at + 2]) : min(bars - 1, data[at + (one ? 0 : part)] * bars / 255 | 0);
    counts[bin] += one || part === 3 ? 1 : data[at + 3];
  }
  return heights(counts);
}

function reach(numbers: Iterable<number>) {
  let low = Infinity, high = -Infinity, next = -Infinity;
  for (const n of numbers) {
    if (n < low) low = n;
    if (n > high) [next, high] = [high, n];
    else if (n > next && n < high) next = n;
  }
  if (next > low && high - low > 10 * (next - low)) high = next;
  if (low === high) [low, high] = low ? [min(low, 0), max(low, 0)] : [0, 1];
  const step = gp.roundUp((high - low) / 10), at = (n: number) => Number((n * step).toPrecision(12));
  return { low: at(floor(low / step + 1e-6)), high: at(ceil(high / step - 1e-6)) };
}

export function survey(image: Picture) {
  const format = kindOf(image);
  if (!holdsNumbers(format)) return { low: 0, high: 1, counts: histogram(image) };
  const data = sampled(image)?.data ?? [], wide = format === "rg32f" ? 2 : 1, step = wide * (ceil(data.length / wide / 1e4) | 1);
  const numbers: number[] = [], counts = new Float64Array(bars);
  for (let i = 0; i < data.length; i += step) {
    const n = wide === 2 ? hypot(data[i], data[i + 1]) : data[i];
    if (Number.isFinite(n)) numbers.push(n);
  }
  if (!numbers.length) return { low: 0, high: 1, counts: null };
  const { low, high } = reach(numbers);
  for (const n of numbers) if (n <= high) counts[min(bars - 1, floor((n - low) / (high - low) * bars))]++;
  return { low, high, counts: heights(counts) };
}

export function skyline(counts: Float64Array, { x, y, w, h }: { readonly x: number; readonly y: number; readonly w: number; readonly h: number }) {
  const foot = y + h, tops = Array.from(counts, (level, i): Vector2 => [x + (i + 0.5) * w / counts.length, foot - level * h]);
  return gp.trail([[x, foot], ...tops, [x + w, foot]], true);
}
