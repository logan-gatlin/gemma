import type { Sound } from "./types.ts";

const { PI, abs, log10, max, min, round, sin, tan } = Math;
const powerAt = (lufs: number) => 10 ** ((lufs + 0.691) / 10);
const absolute = powerAt(-70);
const lufs = (energy: number) => energy > 0 ? -0.691 + 10 * log10(energy) : null;
const db = (peak: number) => peak > 0 ? 20 * log10(peak) : null;

function weighting(rate: number) {
  const shelf = tan(PI * 1681.974450955533 / rate), high = 10 ** (3.999843853973347 / 20);
  const k = shelf ** 2, q = shelf / 0.7071752369554196, middle = high ** 0.4996667741545416 * q, a = 1 + q + k;
  const cut = tan(PI * 38.13547087602444 / rate), u = cut ** 2, v = cut / 0.5003270373238773, b = 1 + v + u;
  return {
    b0: (high + middle + k) / a, b1: 2 * (k - high) / a, b2: (high - middle + k) / a,
    a1: 2 * (k - 1) / a, a2: (1 - q + k) / a, c1: 2 * (u - 1) / b, c2: (1 - v + u) / b,
  };
}

const half = 16, taps = 2 * half;
function bessel(x: number) {
  let sum = 1, term = 1;
  for (let k = 1; k < 24; k++) sum += term *= x / (4 * k * k);
  return sum;
}

function phase(fraction: number) {
  const row = Float64Array.from({ length: taps }, (_, i) => {
    const x = i - (half - 1) - fraction;
    return sin(PI * x) / (PI * x) * bessel(81 * (1 - (x / half) ** 2));
  });
  const total = row.reduce((a, b) => a + b);
  return row.map(n => n / total);
}

let phases: Float64Array[] | undefined;
interface Peaks { left: number; right: number; at: number; tail: Float32Array }

function peaks(samples: Float32Array, start: number, last?: Peaks): Peaks {
  const filters = phases ??= [phase(0.25), phase(0.5), phase(0.75)];
  const past = (taps - 1) * 2, joined = new Float32Array(past + samples.length);
  if (last) joined.set(last.tail);
  joined.set(samples, past);
  let { left = 0, right = 0, at = 0 } = last ?? {};
  for (let i = 0; i < samples.length; i += 2) {
    const frame = start + i / 2, a = abs(samples[i]), b = abs(samples[i + 1]);
    if (max(a, b) > max(left, right)) at = frame;
    left = max(left, a);
    right = max(right, b);
    for (let j = 0; j < filters.length; j++) {
      const row = filters[j];
      let l = 0, r = 0;
      for (let k = 0; k < taps; k++) {
        l += row[k] * joined[i + k * 2];
        r += row[k] * joined[i + k * 2 + 1];
      }
      if (max(abs(l), abs(r)) > max(left, right)) at = max(0, frame - half + (j + 1) * 0.25);
      left = max(left, abs(l));
      right = max(right, abs(r));
    }
  }
  return { left, right, at, tail: joined.slice(-past) };
}

interface Programme {
  blocks: { powers: Float64Array; totals: Float64Array }[];
  count: number;
  sum: number;
  integrated: number | null;
  loudest: number;
}

function gate(before: Programme, energy: number): Programme {
  if (energy <= absolute) return before;
  const blocks = before.blocks.slice(), sum = before.sum + energy, count = before.count + 1;
  let powers = Float64Array.of(energy);
  while (blocks.at(-1)?.powers.length === powers.length) {
    const joined = new Float64Array(2 * powers.length);
    joined.set(blocks.pop()!.powers);
    joined.set(powers, powers.length);
    powers = joined;
  }
  powers.sort();
  const totals = new Float64Array(powers.length + 1);
  for (let i = powers.length - 1; i >= 0; i--) totals[i] = totals[i + 1] + powers[i];
  blocks.push({ powers, totals });
  const threshold = sum / count / 10;
  let kept = 0, above = 0;
  for (const { powers, totals } of blocks) {
    let low = 0, high = powers.length;
    while (low < high) {
      const mid = (low + high) >>> 1;
      if (powers[mid] > threshold) high = mid;
      else low = mid + 1;
    }
    kept += totals[low];
    above += powers.length - low;
  }
  return { blocks, sum, count, integrated: lufs(kept / above), loudest: before.loudest };
}

export interface Pass extends Programme {
  rate: number;
  end: number;
  length: number;
  peak: Peaks;
  state: Float64Array;
  slices: number[];
  partial: number;
  steps: number;
  gap: boolean;
}

export function measure({ rate, samples }: Sound, start: number, last?: Pass): Pass {
  if (last && (last.end > start || last.rate !== rate)) last = undefined;
  const before = last?.end === start ? last : undefined;
  const state = before?.state.slice() ?? new Float64Array(8), slices = before?.slices.slice() ?? [];
  const { b0, b1, b2, a1, a2, c1, c2 } = weighting(rate);
  let { length = 0, partial = 0, steps = 0 } = before ?? {};
  let programme: Programme = last ?? { blocks: [], sum: 0, count: 0, integrated: null, loudest: 0 };
  let loudest = programme.loudest, until = round((steps + 1) * rate / 10);
  for (let i = 0; i < samples.length; i += 2) {
    for (let j = 0; j < 2; j++) {
      const x = samples[i + j], high = b0 * x + state[j], y = high + state[j + 4];
      state[j] = b1 * x - a1 * high + state[j + 2];
      state[j + 2] = b2 * x - a2 * high;
      state[j + 4] = state[j + 6] - 2 * high - c1 * y;
      state[j + 6] = high - c2 * y;
      partial += y * y;
    }
    if (++length < until) continue;
    slices.push(partial);
    steps++;
    partial = 0;
    until = round((steps + 1) * rate / 10);
    if (slices.length > 30) slices.shift();
    if (slices.length >= 4) {
      const power = slices.slice(-4).reduce((a, b) => a + b);
      programme = gate(programme, power / (length - round((steps - 4) * rate / 10)));
    }
    if (slices.length === 30) loudest = max(loudest, slices.reduce((a, b) => a + b) / (rate * 3));
  }
  const peak = peaks(samples, start, before?.peak);
  if (last && !before) {
    const previous = peaks(new Float32Array(2 * half), last.end, last.peak);
    if (max(previous.left, previous.right) >= max(peak.left, peak.right)) peak.at = min(last.end - 1, previous.at);
    peak.left = max(peak.left, previous.left);
    peak.right = max(peak.right, previous.right);
  }
  return { ...programme, rate, end: start + samples.length / 2, length, peak, state, slices, partial, steps, loudest, gap: !!last && (last.gap || !before) };
}

export function readings(pass?: Pass) {
  const peak = pass && peaks(new Float32Array(2 * half), pass.end, pass.peak);
  return {
    integrated: pass?.integrated ?? null, short: lufs(pass?.loudest ?? 0),
    left: db(peak?.left ?? 0), right: db(peak?.right ?? 0),
    peak: peak ? db(max(peak.left, peak.right)) : null,
    time: pass && peak && (peak.left || peak.right) ? min(pass.end - 1, peak.at) / pass.rate : null,
  };
}
