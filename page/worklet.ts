import { standard } from "../libraries/core/blocks.ts";
import type { Stream } from "../src/audio.ts";

declare const currentFrame: number;
declare class AudioWorkletProcessor { readonly port: MessagePort }
declare function registerProcessor(name: string, processor: typeof Player): void;
interface Slice { readonly rise: boolean; readonly at: number; readonly end: number; readonly data: Float32Array; next?: Slice }
interface Batch { readonly streams: readonly Stream[]; readonly blocks: readonly Float32Array[] }

const rate = standard, fade = 96, reserve = 640, scale = 1000, maximum = 32768;
const capacity = maximum + Math.ceil(maximum / scale) + 4;
function sample(data: Float32Array, cover: Uint8Array, i: number, f: number) {
  if (!f) return data[i];
  const b = data[i], a = cover[i - 1] ? data[i - 1] : b, c = cover[i + 1] ? data[i + 1] : b;
  const d = cover[i + 1] && cover[i + 2] ? data[i + 2] : c;
  return b + f * (c - b + (f - 1) * ((a - 2 * b + c) / 2 + (f + 1) * (d - 3 * c + 3 * b - a) / 6));
}
class Player extends AudioWorkletProcessor {
  readonly due = new Map<string, { time: number; frame: number }>();
  readonly period: number;
  first?: Slice;
  last?: Slice;
  channel?: MessagePort;
  running = true;
  origin = -Infinity;
  drift = 0;
  offset = 0;
  target = 0;
  left = 0;
  right = 0;
  remaining = 0;
  readonly cover = new Uint8Array(capacity);
  readonly mixLeft = new Float32Array(capacity);
  readonly mixRight = new Float32Array(capacity);

  constructor({ processorOptions: { hz } }: { processorOptions: { hz: number } }) {
    super();
    this.period = Math.round(rate / hz);
    this.port.onmessage = ({ data }: MessageEvent<MessagePort | null>) => {
      if (data) {
        this.channel = data;
        data.onmessage = ({ data }: MessageEvent<Batch>) => this.append(data);
      } else {
        this.running = false;
        this.channel?.close();
      }
    };
  }

  append({ streams, blocks }: Batch) {
    let newest = -Infinity, released = 0;
    for (const stream of streams) newest = Math.max(newest, stream.end);
    const origin = currentFrame + reserve + this.period - Math.round(newest * rate);
    const error = this.origin - origin - this.offset / scale, reset = Math.abs(error) > reserve;
    if (reset) {
      for (let part = this.first; part; part = part.next) released += part.data.length;
      this.first = this.last = undefined;
      this.due.clear();
      this.origin = origin;
      this.drift = this.offset = this.target = 0;
    } else if (this.offset === this.target) {
      this.drift += (error - this.drift) / 120;
      if (Math.abs(this.drift) > 128) {
        this.target += Math.round(this.drift) * scale;
        this.drift = 0;
      }
    }
    const now = currentFrame + Math.round(this.offset / scale);
    for (const [key, last] of this.due) if (last.frame < now) this.due.delete(key);
    for (let i = 0; i < streams.length; i++) {
      const { group, start, end } = streams[i], last = this.due.get(group);
      const from = last && Math.abs(last.time - start) < 1e-8 ? last.frame : this.origin + Math.round(start * rate);
      const rise = reset || from < now, at = rise ? Math.max(from, now + this.remaining + fade) : from;
      const data = at === from ? blocks[i] : blocks[i].subarray((at - from) * 2);
      released += blocks[i].length - data.length;
      if (!data.length) continue;
      const slice = { rise, at, end: at + data.length / 2, data };
      if (this.last) this.last.next = slice;
      else this.first = slice;
      this.last = slice;
      this.due.set(group, { time: end, frame: slice.end });
    }
    if (released) this.channel?.postMessage(released);
  }

  process(_: unknown, outputs: Float32Array[][]) {
    if (!this.running) return false;
    const [left, right] = outputs[0], { mixLeft, mixRight, cover } = this, extra = Math.ceil(left.length / scale);
    const start = currentFrame + Math.floor(this.offset / scale) - 1, end = start + left.length + extra + 4;
    cover.fill(0, 0, end - start);
    mixLeft.fill(0, 0, end - start);
    mixRight.fill(0, 0, end - start);
    let previous: Slice | undefined, released = 0;
    for (let part = this.first; part; part = part.next) {
      const { at, data } = part, stop = Math.min(part.end, end);
      if (part.rise) for (let frame = Math.max(at - fade, start); frame < Math.min(at, end); frame++) {
        const i = frame - start;
        if (cover[i] === 2) continue;
        const gain = 1 - (at - frame) / (fade + 1);
        cover[i] = 1;
        mixLeft[i] += data[0] * gain;
        mixRight[i] += data[1] * gain;
      }
      for (let frame = Math.max(at, start); frame < stop; frame++) {
        const i = frame - start, source = (frame - at) * 2;
        if (cover[i] === 1) mixLeft[i] = mixRight[i] = 0;
        cover[i] = 2;
        mixLeft[i] += data[source];
        mixRight[i] += data[source + 1];
      }
      if (part.end <= start + left.length - extra) {
        if (previous) previous.next = part.next;
        else this.first = part.next;
        released += data.length;
      } else previous = part;
    }
    this.last = previous;
    if (released) this.channel?.postMessage(released);
    for (let j = 0; j < left.length; j++) {
      const x = ((currentFrame - start + j) * scale + this.offset) / scale, i = Math.floor(x), f = x - i;
      this.offset += Math.sign(this.target - this.offset);
      if (cover[i]) {
        this.left = left[j] = Math.max(-1, Math.min(1, sample(mixLeft, cover, i, f))) || 0;
        this.right = right[j] = Math.max(-1, Math.min(1, sample(mixRight, cover, i, f))) || 0;
        this.remaining = fade;
      } else if (this.remaining) {
        const gain = this.remaining-- / (fade + 1);
        left[j] = this.left * gain;
        right[j] = this.right * gain;
      }
    }
    return true;
  }
}
registerProcessor("gemma", Player);
