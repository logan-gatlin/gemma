import { rounding, stereo } from "../libraries/core/blocks.ts";
import type { Sound } from "../libraries/core/index.ts";
import type { Clock, Clocks } from "./types.ts";

export function isSound(value: unknown): value is Sound {
  if (!value || typeof value !== "object" || !Object.hasOwn(value, "samples") || !Object.hasOwn(value, "rate")) return false;
  const { samples, rate } = value as Sound;
  return samples instanceof Float32Array && samples.length % 2 === 0 && Number.isInteger(rate) && rate > 0;
}

const sizes = new WeakMap<object, number>();
function size(value: unknown): number {
  if (!value || typeof value !== "object" || ArrayBuffer.isView(value)) return 0;
  const known = sizes.get(value);
  if (known !== undefined) return known;
  const seen = new Set<object>();
  let bytes = 0, sound = false;
  function count(item: unknown): void {
    if (!item || typeof item !== "object") {
      bytes += typeof item === "string" ? 2 * item.length : 8;
      return;
    }
    if (seen.has(item)) return;
    seen.add(item);
    if (ArrayBuffer.isView(item)) return count(item.buffer);
    if (item instanceof ArrayBuffer || typeof SharedArrayBuffer !== "undefined" && item instanceof SharedArrayBuffer) {
      bytes += item.byteLength;
      return;
    }
    sound ||= isSound(item);
    bytes += 8;
    for (const child of Array.isArray(item) ? item : Object.values(item)) count(child);
  }
  count(value);
  const total = sound ? bytes : 0;
  sizes.set(value, total);
  return total;
}

export const heard = (value: unknown) => size(value) > 0;
export const plainSound = (value: unknown): value is Sound => isSound(value) && Object.keys(value).length === 2;
const limit = 16 * 1024 * 1024;

class Playout {
  private readonly samples: Float32Array;
  private readonly recent: { until: number; low: number; high: number }[] = [];
  private end = 0;
  private written = 0;
  private seen = 0;
  private arrival?: number;
  private jitter = 0;
  private cursor?: number;
  private start = 0;
  private gain = 1;
  delay = 0;
  presented = -Infinity;
  private readonly gaps: { frame: number; ms: number }[] = [];
  readonly rate: number;
  constructor(rate: number) {
    this.rate = rate;
    this.samples = stereo(Math.min(rate, limit / 8));
  }

  get pending() { return this.written > (this.cursor ?? this.start); }

  add(sound: Sound, at: number) {
    const { samples } = sound, frames = samples.length / 2, length = this.samples.length;
    if (!frames) return;
    const gap = at - this.end - frames * 1000 / this.rate;
    if (Math.abs(gap) > 100) this.arrival = undefined;
    const seam = this.pending && Math.abs(gap) > 1;
    if (seam) {
      this.gaps.push({ frame: this.written, ms: gap });
      const fade = Math.min(this.written - (this.cursor ?? this.start), Math.ceil(this.rate * 0.005));
      for (let i = 0; i < fade; i++) {
        const index = 2 * (this.written - i - 1) % length;
        this.samples[index] *= i / fade;
        this.samples[index + 1] *= i / fade;
      }
    }
    if (Math.abs(gap) > 500) this.recent.length = 0;
    const input = samples.subarray(-length), offset = ((this.written + frames) * 2 - input.length) % length;
    this.samples.set(input.subarray(0, length - offset), offset);
    if (input.length + offset > length) this.samples.set(input.subarray(length - offset));
    this.written += frames;
    this.start = Math.max(this.start, this.written - length / 2);
    while (this.gaps.length && this.gaps[0].frame <= this.start) this.gaps.shift();
    if (seam) {
      const fade = Math.min(frames, Math.ceil(this.rate * 0.005));
      for (let i = 0; i < fade; i++) {
        const index = 2 * (this.written - frames + i) % length;
        this.samples[index] *= i / fade;
        this.samples[index + 1] *= i / fade;
      }
    }
    this.end = at;
  }

  read(now: number, count: number, hz: number): Sound {
    const { rate, written, samples: store, recent } = this;
    const samples = stereo(count), sound = Object.freeze({ rate, samples });
    if (!count || !this.pending) {
      if (!this.pending) this.delay = 0;
      return sound;
    }
    const age = Math.max(0, now - this.end), step = 1000 / hz;
    const fresh = this.seen !== written;
    if (fresh) {
      this.seen = written;
      if (this.arrival !== undefined) {
        const interval = now - this.arrival;
        this.jitter = interval > 1000 ? 0 : Math.max(this.jitter * Math.exp(-interval / 240000), interval);
      }
      this.arrival = now;
      while (recent.length && recent[0].until < now - 5000) recent.shift();
      let window = recent.at(-1);
      if (!window || now >= window.until) {
        window = { until: now + 500, low: age, high: age };
        recent.push(window);
      }
      window.low = Math.min(window.low, age);
      window.high = Math.max(window.high, age);
    }
    let low = Infinity, high = 0;
    for (const bin of recent) {
      low = Math.min(low, bin.low);
      high = Math.max(high, bin.high);
    }
    const reserve = Math.min(600, Math.max(low, this.jitter * 1.3 + 2 * step, high - low + Math.max(3 * step, low / 2)));
    const target = low + reserve, perMs = rate / 1000;
    const margin = fresh ? Math.max(step, target - age) : Math.max(0, target - age);
    const wanted = written - Math.round(margin * perMs) - count;
    const previous = this.cursor;
    this.delay = target;
    if (age > 1500) {
      this.start = written;
      this.cursor = undefined;
      this.delay = 0;
      return sound;
    }
    if (previous === undefined && wanted < this.start && age < target) return sound;
    const tolerance = Math.max(step * 2, 10) * perMs;
    const slide = previous === undefined || previous < this.start || fresh && wanted - previous > tolerance;
    const first = slide ? Math.max(this.start, wanted) : previous;
    const fade = Math.min(count, Math.ceil(rate * 0.005));
    const copy = Math.min(count, written - first);
    const slow = !slide && previous - wanted > tolerance && copy === count && copy > 1
      ? Math.ceil(copy * Math.min(0.02, (previous - wanted) / rate)) : 0;
    for (let i = 0; i < copy; i++) {
      const position = first + i - i * slow / copy;
      const index = 2 * Math.floor(position) % store.length;
      let left = store[index], right = store[index + 1];
      if (slow) {
        const fraction = position % 1, next = (index + 2) % store.length;
        left += (store[next] - left) * fraction;
        right += (store[next + 1] - right) * fraction;
      }
      if (slide && i < fade) {
        const old = previous === undefined ? -1 : previous + i;
        const from = 2 * old % store.length, mix = (i + 1) / fade;
        const valid = old >= this.start && old < written;
        left = left * mix + (valid ? store[from] : 0) * (1 - mix);
        right = right * mix + (valid ? store[from + 1] : 0) * (1 - mix);
      }
      this.gain = Math.min(1, this.gain + 1 / fade, (written - position - 1) / fade);
      samples[2 * i] = left * this.gain;
      samples[2 * i + 1] = right * this.gain;
    }
    this.start = first + copy - slow;
    this.cursor = this.start === written ? undefined : this.start;
    this.presented = this.end - (written - this.start) / perMs;
    for (const gap of this.gaps) if (gap.frame > this.start) this.presented -= gap.ms;
    this.delay = Math.max(0, now - this.presented);
    return sound;
  }
}

export class Stream {
  private readonly queue: unknown[] = [];
  private offset = 0;
  private bytes = 0;
  private sent = false;
  private behind = 0;
  private rate = 0;
  private reserve?: number;
  private remote?: Playout;
  fault?: string;

  private readonly changed: () => void;
  constructor(changed: () => void) { this.changed = changed; }

  get pending() { return this.ready || this.sent; }
  get ready() { return this.queue.length > 0 || !!this.remote?.pending; }
  get delay() { return this.remote?.delay; }
  get presented() { return this.remote?.pending || this.remote?.delay ? this.remote.presented : undefined; }
  get held() { return this.queue; }

  private overflow() {
    this.remote = undefined;
    this.queue.length = this.bytes = this.offset = this.behind = 0;
    if (!this.fault) this.changed();
    this.fault = "More sound crossed the group than Gemma could keep";
    this.sent = true;
  }

  offer(value: unknown, clock?: Clock) {
    if (clock?.delta || !plainSound(value)) this.take(value);
  }

  take(value: unknown, at?: number) {
    if (at !== undefined && plainSound(value)) {
      if (this.fault) this.changed();
      this.fault = undefined;
      this.queue.length = this.bytes = this.offset = this.behind = 0;
      if (this.remote?.rate !== value.rate) this.remote = new Playout(value.rate);
      this.remote.add(value, at);
      return;
    }
    this.remote = undefined;
    const bytes = size(value);
    if (!bytes) return;
    if (this.bytes + bytes > limit || this.queue.length >= 4096) return this.overflow();
    if (this.fault) this.changed();
    this.fault = undefined;
    this.queue.push(value);
    this.bytes += bytes;
  }

  private drop() {
    const value = this.queue.shift();
    this.bytes -= size(value);
    this.offset = 0;
    return value;
  }

  read(current: unknown, clocks: Clocks, clock: Clock, now = clock.ms) {
    this.sent = this.ready;
    if (this.fault) return null;
    if (this.remote) {
      if (plainSound(current)) {
        const count = clocks.span(this.remote.rate, clock).count;
        if (!Number.isSafeInteger(count) || count * 8 > limit) {
          this.overflow();
          return null;
        }
        return this.remote.read(now, count, clock.hz);
      }
      this.remote = undefined;
    }
    const first = this.ready ? this.queue[0] : current;
    if (!plainSound(first)) {
      if (this.rate && Array.isArray(first) && first.length === 1 && first[0] === null) {
        const count = clocks.span(this.rate, clock).count;
        if (Number.isSafeInteger(count) && count * 8 <= limit) return Object.freeze({ rate: this.rate, samples: stereo(count) });
      }
      this.behind = 0;
      return this.ready ? this.drop() : size(current) ? null : current;
    }
    const { rate } = first;
    const count = clocks.span(rate, clock).count + (rate === this.rate ? this.behind : 0);
    this.rate = rate;
    if (!Number.isSafeInteger(count) || count * 8 > limit) {
      this.overflow();
      return null;
    }
    const samples = stereo(count);
    let at = 0;
    while (this.ready) {
      const part = this.queue[0];
      if (!plainSound(part) || part.rate !== rate) break;
      if (part.samples.length && this.reserve !== 0) {
        this.reserve ??= 2 * Math.round(rate / clock.hz);
        at = Math.min(this.reserve, samples.length);
        this.reserve -= at;
      }
      const length = Math.min(samples.length - at, part.samples.length - this.offset);
      samples.set(part.samples.subarray(this.offset, this.offset + length), at);
      this.offset += length;
      at += length;
      if (this.offset < part.samples.length) break;
      this.drop();
    }
    const gap = count - at / 2;
    this.behind = this.sent && gap <= rounding ? gap : 0;
    return Object.freeze({ rate, samples: this.behind ? samples.subarray(0, at) : samples });
  }
}
