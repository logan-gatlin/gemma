import type { Sound } from "./types.ts";

export const standard = 48000;

export function stereo(frames: number) {
  if (!Number.isInteger(frames) || frames < 0 || frames > 0x0fffffff) throw "This sound needs too many samples.";
  return new Float32Array(2 * frames);
}

export function past(previous: Sound | undefined, block: Sound, frames: number): Sound {
  const { samples, rate } = block, size = frames * 2;
  if (samples.length >= size) return { samples: samples.length === size ? samples : samples.slice(samples.length - size), rate };
  const joined = stereo(frames), gap = size - samples.length;
  if (previous?.rate === rate) {
    const tail = previous.samples.subarray(-gap);
    joined.set(tail, gap - tail.length);
  }
  joined.set(samples, gap);
  return { samples: joined, rate };
}

const radius = 16, phases = 512;
let table: Float32Array | undefined;

export function bessel(x: number) {
  let sum = 1, term = 1;
  for (let k = 1; k < 24; k++) sum += term *= x / (4 * k * k);
  return sum;
}

function weights() {
  const peak = bessel(81);
  return Float32Array.from({ length: radius * phases + 2 }, (_, i) => {
    const x = i / phases, t = Math.PI * x;
    if (x >= radius) return 0;
    return (i ? Math.sin(0.94 * t) / t : 0.94) * bessel(81 * (1 - (x / radius) ** 2)) / peak;
  });
}

export function kernel(speed: number) {
  const scale = Math.max(1, Math.abs(speed)), reach = Math.ceil(radius * scale), step = phases / scale;
  const curve = table ??= weights();
  function sample(data: Float32Array, at: number, out: Float32Array, index: number, units = 1) {
    const center = Math.floor(at / units), fraction = (at - center * units) / units, end = center + reach;
    let left = 0, right = 0, total = 0;
    for (let j = center - reach + 1; j <= end; j++) {
      const u = Math.abs(j - center - fraction) * step;
      if (u >= radius * phases) continue;
      const i = Math.floor(u), w = curve[i] + (u - i) * (curve[i + 1] - curve[i]);
      total += w;
      if (j >= 0 && j * 2 < data.length) {
        left += w * data[j * 2];
        right += w * data[j * 2 + 1];
      }
    }
    out[index] = left / total;
    out[index + 1] = right / total;
  }
  return { reach, sample };
}

export interface Conversion {
  readonly source: number;
  readonly rate: number;
  readonly delay: number;
  readonly balance: number;
  readonly tail: Float32Array;
  readonly stage?: Conversion;
}

export function latency(source: number, rate: number): number {
  if (source === rate) return 0;
  if (source > 8 * rate) return radius + Math.ceil((latency(source, 4 * rate) + 2) / 4);
  return Math.max(radius, Math.ceil((radius + 0.5) * rate / source - 0.5));
}

export const rounding = 4;

export function short(source: number, rate: number, missing: number, balance = 0) {
  return Math.round((missing * source - balance) / Math.max(source, rate)) > rounding;
}

function continued(state: Conversion | undefined, source: number, rate: number, delay: number) {
  return state?.source === source && state.rate === rate && state.delay === delay ? state : undefined;
}

export function cut(block: Sound, rate: number, state: Conversion | undefined, count: number, delay = latency(block.rate, rate)) {
  const source = block.rate, last = continued(state, source, rate, delay);
  const total = block.samples.length / 2 * rate + (last?.balance ?? 0);
  if (short(source, rate, count, total)) return count;
  return Math.min(count, Math.max(0, Math.round(total / source)));
}

export function convert(block: Sound, rate: number, state?: Conversion, count?: number, delay = latency(block.rate, rate), waiting = 0): { sound: Sound; state?: Conversion; dropped?: number } {
  const source = block.rate, frames = block.samples.length / 2;
  const last = continued(state, source, rate, delay);
  const balance = last?.balance ?? 0, total = frames * rate + balance;
  const length = count ?? Math.max(0, Math.round(total / source));
  if (source === rate && !delay && !balance && frames === length) return { sound: block };
  if (!length && !frames) return { sound: { ...block, rate }, state: last };
  if (source > rate * 8 && Math.max(length, 2 * delay) * (source / rate) > 0x0fffffff) throw "This sound needs too many samples.";
  const extra = total - length * source, unit = Math.max(source, rate);
  const surplus = -Math.round((waiting * source - extra) / unit);
  const dropped = Math.min(frames, Math.max(0, Math.ceil((surplus - rounding) * unit / rate)));
  if (dropped) block = { ...block, samples: block.samples.subarray(0, 2 * (frames - dropped)) };
  const next = extra - dropped * rate;
  const result = resample(block, rate, last, length, delay, next < -Math.max(source, rate) || source === rate && next < 0 ? 0 : next);
  return dropped ? { ...result, dropped } : result;
}

function resample(block: Sound, rate: number, last: Conversion | undefined, length: number, delay: number, next: number): { sound: Sound; state: Conversion } {
  const source = block.rate, balance = last?.balance ?? 0, samples = stereo(length);
  const stage = source > rate * 8 ? resample(block, rate * 4, last?.stage, length * 4, (delay - radius) * 4, next * 4) : undefined;
  const input = stage?.sound ?? block, start = (last?.tail.length ?? 0) / 2;
  const data = start ? stereo(start + input.samples.length / 2) : input.samples;
  if (last && start) {
    data.set(last.tail);
    data.set(input.samples, 2 * start);
  }
  const offset = (start + (stage?.state.delay ?? 0)) * rate - delay * input.rate - (stage ? 0 : balance);
  let keep = 0;
  if (source === rate) {
    const from = offset / rate, first = Math.max(0, from), end = Math.min(data.length / 2, from + length);
    if (end > first) samples.set(data.subarray(2 * first, 2 * end), 2 * (first - from));
  } else {
    const { sample, reach } = kernel(input.rate / rate);
    keep = reach;
    for (let i = 0; i < length; i++) sample(data, offset + i * input.rate, samples, i * 2, rate);
  }
  const until = (offset + length * input.rate) / rate, first = Math.max(0, Math.floor(until) - keep);
  const tail = data.slice(2 * first);
  return { sound: { ...block, samples, rate }, state: { source, rate, delay, balance: next, tail, ...stage && { stage: stage.state } } };
}

export interface Ramp { value: number; goal: number; step: number; left: number; before?: Ramp; wait?: number }

export function ramp(previous: Ramp | undefined, goal: number, frames: number, wait = 0): Ramp {
  if (previous?.goal === goal) return { ...previous };
  if (!previous || !frames || previous.value === goal && !previous.left) return { value: goal, goal, step: 0, left: 0 };
  if (wait) return { value: previous.value, goal, step: 0, left: wait + frames, before: { ...previous }, wait };
  return { value: previous.value, goal, step: (goal - previous.value) / frames, left: frames };
}

export function next(ramp: Ramp) {
  if (ramp.wait && ramp.before) {
    ramp.value = next(ramp.before);
    ramp.left--;
    if (!--ramp.wait) {
      ramp.before = undefined;
      ramp.step = (ramp.goal - ramp.value) / ramp.left;
    }
  } else if (ramp.left) ramp.value = --ramp.left ? ramp.value + ramp.step : ramp.goal;
  return ramp.value;
}

export function glide(rate: number, period: number, count: number, live: boolean) {
  const reach = Math.max(1, Math.round(rate * Math.min(0.02, period)));
  return { frames: Math.max(reach, Math.round(rate * 0.004)), wait: live ? Math.max(0, count - reach) : 0 };
}

export type Ending = readonly [left: number, right: number, elapsed: number];

export function ending(left: number, right: number): Ending | undefined {
  if (!Number.isFinite(left)) left = 0;
  if (!Number.isFinite(right)) right = 0;
  return left || right ? [left, right, 0] : undefined;
}

export function leave([left, right, elapsed]: Ending, samples: Float32Array, rate: number): Ending | undefined {
  const length = Math.max(1, Math.round(rate * 0.002)), start = Math.round(elapsed * rate);
  const count = Math.min(length - start, samples.length / 2);
  for (let i = 0; i < count; i++) {
    const gain = (length - start - i - 1) / length;
    samples[2 * i] += left * gain;
    samples[2 * i + 1] += right * gain;
  }
  if (start + count < length) return [left, right, (start + count) / rate];
}

export type Part = readonly [key: string, block: Sound, level: number];
export type Channels = Record<string, { gain: Ramp; source: number; rate: number; fade: Ramp; waiting: number; conversion?: Conversion; dropped?: number; end?: Ending }>;

export function overflow(channels: Channels) {
  return Object.values(channels).some(channel => channel.dropped) ? "Sound arrived faster than the clock. Extra samples were dropped." : null;
}

export function format(parts: readonly Part[], previous: Channels | undefined, span: typeof import("./internal.ts").soundSpan) {
  const source = parts[0][1].rate, rate = parts.every(([, block]) => block.rate === source) ? source : standard;
  let delay = 0, waiting = 0;
  for (const [key, block] of parts) {
    const last = previous?.[key];
    if (last?.source === block.rate && last.rate === rate) waiting = last.waiting;
    delay = Math.max(delay, latency(block.rate, rate));
  }
  const clock = span(rate), due = waiting + clock.count;
  let count = due;
  for (const [key, block] of parts) count = Math.min(count, cut(block, rate, previous?.[key]?.conversion, due, delay));
  return { ...clock, rate, delay, count, waiting: due - count };
}

export function combine(parts: readonly Part[], channels: Channels, previous: Channels | undefined, period: number, layout: ReturnType<typeof format> & { fadeEdges?: boolean }, product = false): Sound {
  const { rate, delay, count, waiting, live } = layout, samples = stereo(count), { frames, wait } = glide(rate, period, count, live);
  if (layout.empty) return { ...parts[0][1], samples, rate };
  if (product) samples.fill(1);
  for (const [key, block, level] of parts) {
    const prior = previous?.[key], last = prior?.end?.[2] ? undefined : prior;
    const gain = ramp(last?.gain, level, frames, wait);
    const { sound, state, dropped } = convert(block, rate, last?.conversion, count, delay, waiting);
    const changed = last ? block.rate !== last.source || rate !== last.rate : layout.fadeEdges && previous && layout.first > 0;
    const fade = ramp(changed ? ramp(undefined, 0, 0) : last?.fade, 1, Math.round(rate * 0.005));
    channels[key] = { gain, source: block.rate, rate, fade, waiting, ...state && { conversion: state }, ...dropped && { dropped } };
    const data = sound.samples;
    for (let i = 0; i < samples.length; i += 2) {
      const value = next(gain) * next(fade);
      if (product) {
        samples[i] *= data[i] * value;
        samples[i + 1] *= data[i + 1] * value;
      } else {
        samples[i] += data[i] * value;
        samples[i + 1] += data[i + 1] * value;
      }
    }
    const levelAtEnd = gain.value * fade.value;
    if (layout.playing || layout.fadeEdges) {
      const end = count ? ending(data[data.length - 2] * levelAtEnd, data[data.length - 1] * levelAtEnd) : last?.end;
      if (end) channels[key].end = end;
    }
  }
  return { ...parts[0][1], rate, samples };
}
