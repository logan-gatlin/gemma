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

export class Stream {
  private readonly queue: unknown[] = [];
  private offset = 0;
  private bytes = 0;
  private sent = false;
  private behind = 0;
  private rate = 0;
  private reserve?: number;
  fault?: string;

  private readonly changed: () => void;
  constructor(changed: () => void) { this.changed = changed; }

  get pending() { return this.queue.length > 0 || this.sent; }
  get ready() { return this.queue.length > 0; }
  get held() { return this.queue; }

  private overflow() {
    this.queue.length = this.bytes = this.offset = this.behind = 0;
    if (!this.fault) this.changed();
    this.fault = "More sound crossed the group than Gemma could keep";
    this.sent = true;
  }

  offer(value: unknown, clock?: Clock) {
    if (clock?.delta || !plainSound(value)) this.take(value);
  }

  take(value: unknown) {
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

  read(current: unknown, clocks: Clocks, clock: Clock) {
    this.sent = this.ready;
    if (this.fault) return null;
    const first = this.ready ? this.queue[0] : current;
    if (!plainSound(first)) {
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
