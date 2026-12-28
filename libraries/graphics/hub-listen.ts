import type { Sound } from "@gemma/core";
import type { Heard } from "./hub-hear.ts";
import { Transcript, type Span } from "./hub-transcript.ts";

const rate = 16000, frame = 320, reach = 56, phases = 1024;
let table: Float64Array | undefined;

function taps() {
  return Float64Array.from({ length: reach * phases + 2 }, (_, i) => {
    const x = i * Math.PI / phases, a = x / reach;
    const window = 0.35875 + 0.48829 * Math.cos(a) + 0.14128 * Math.cos(2 * a) + 0.01168 * Math.cos(3 * a);
    return window * (i ? Math.sin(0.915 * x) / x : 0.915);
  });
}

export function mono(source: number) {
  const scale = Math.max(1, source / rate), radius = Math.ceil(reach * scale);
  const delay = source === rate ? 0 : Math.ceil(radius * rate / source);
  let tail = new Float32Array(0), balance = 0;
  function read(samples: Float32Array, length?: number) {
    const frames = samples.length / 2, total = frames * rate + balance;
    const count = length ?? Math.round(total / source), output = new Float32Array(count);
    const previous = balance;
    balance = Math.abs(total - count * source) <= source + rate ? total - count * source : 0;
    if (!tail.length && !samples.some(sample => sample !== 0)) return output;
    const start = tail.length, data = source === rate ? output : new Float32Array(start + frames);
    data.set(tail);
    for (let i = 0; i < Math.min(frames, data.length - start); i++) data[start + i] = (samples[2 * i] + samples[2 * i + 1]) * 0.5 || 0;
    if (source === rate) return output;
    const offset = start * rate - delay * source - previous;
    const weights = table ??= taps();
    for (let i = 0; i < count; i++) {
      const at = offset + i * source, first = Math.floor(at / rate) - radius + 1;
      let sum = 0, weight = 0;
      for (let j = first; j < first + 2 * radius; j++) {
        const x = Math.abs(j * rate - at) * phases / (rate * scale);
        if (x >= reach * phases) continue;
        const k = Math.floor(x), w = weights[k] + (weights[k + 1] - weights[k]) * (x - k);
        if (j >= 0 && j < data.length) sum += w * data[j];
        weight += w;
      }
      output[i] = sum / weight;
    }
    tail = data.slice(-2 * radius - Math.ceil(source / rate) - 2);
    if (!tail.some(sample => sample !== 0)) tail = new Float32Array(0);
    return output;
  }
  return { source, read, delay };
}

interface Window extends Span { readonly samples: Float32Array; readonly at: number }
type Names = Extract<Heard, { names: string[] }>;

function overlap(samples: Float32Array) {
  const middle = samples.length / 2;
  let cut = middle, least = Infinity;
  for (let at = middle - rate; at <= middle + rate; at += frame) {
    let energy = 0;
    for (let i = at; i < at + 3 * frame; i++) energy += samples[i] ** 2;
    const score = (energy + 1e-8) * (1 + Math.abs(at - middle) / rate);
    if (score < least) {
      least = score;
      cut = at;
    }
  }
  return cut;
}

export class Listener {
  readonly id = crypto.randomUUID();
  readonly source: string;
  readonly exact: boolean;
  readonly speech: boolean;
  private conversion?: ReturnType<typeof mono>;
  private buffer = new Float32Array(8 * rate);
  private first = -1;
  private until = 0;
  private used = 0;
  private voiced = 0;
  private start = 0;
  private quiet = 0;
  private due = 0;
  private pending?: Window;
  private running?: Window;
  private skipped = false;
  private transcript = new Transcript();
  private names?: Names;
  private namedAt = 0;
  error?: string;

  constructor(source: string, exact: boolean, speech: boolean) {
    this.source = source;
    this.exact = exact;
    this.speech = speech;
  }

  rewound(first: number) { return first < this.first; }

  private *append(samples: Float32Array, first: number, closing = false) {
    for (let i = 0; i < samples.length;) {
      const take = Math.min(frame - this.used % frame, samples.length - i);
      this.buffer.set(samples.subarray(i, i + take), this.used);
      this.used += take;
      i += take;
      if (this.used % frame) continue;
      const cursor = first + i;
      let power = 0, change = 0;
      for (let j = this.used - frame; j < this.used; j++) {
        power += this.buffer[j] ** 2;
        if (j > this.used - frame) change += (this.buffer[j] - this.buffer[j - 1]) ** 2;
      }
      const voice = power > frame * 2e-6 && change > power * 0.001 && change < power * 1.7;
      if (this.speech ? voice : power > frame * 1e-8) {
        if (!this.voiced) this.start = cursor - frame;
        this.voiced += frame;
        this.quiet = 0;
      } else this.quiet += frame;
      const final = this.voiced > 0 && this.quiet >= 0.44 * rate;
      const due = !closing && cursor >= this.due && this.used >= (this.speech ? 0.88 : 0.5) * rate;
      if (this.voiced >= (this.speech ? 4 * frame : frame) && (final || due)) {
        yield { samples: this.buffer.slice(0, this.used), at: cursor, from: (cursor - this.used) / rate,
          start: Math.max(this.start, cursor - this.used) / rate, end: (cursor - this.quiet) / rate, final };
        this.due = cursor + (this.speech ? this.used < 4 * rate ? 0.8 : 1.2 : 0.6) * rate;
      }
      if (final) {
        this.used = this.voiced = this.quiet = this.due = 0;
      } else if (this.used === this.buffer.length || !this.voiced && this.used > 6 * frame || !this.speech && this.used >= 2 * rate) {
        const cut = this.used === this.buffer.length ? overlap(this.buffer) : frame;
        this.buffer.copyWithin(0, cut, this.used);
        this.used -= cut;
      }
    }
  }

  private *windows(block: Sound | null, first: number, count: number, last: boolean) {
    if (first === this.first || !count) return;
    const source = block?.rate ?? this.conversion?.source ?? rate;
    if (this.conversion && (first !== this.until || source !== this.conversion.source)) {
      const gap = first - this.until, close = gap < 0 || gap >= rate / 2 || source !== this.conversion.source;
      yield* this.append(new Float32Array(close ? rate / 2 : gap), this.until - this.conversion.delay, close);
      if (close) this.used = this.voiced = this.quiet = this.due = 0;
      this.conversion = undefined;
    }
    this.first = first;
    this.until = first + count;
    const { delay, read } = this.conversion ??= mono(source);
    const frames = Math.round(this.until * source / rate) - Math.round(first * source / rate);
    const samples = read(block?.samples ?? new Float32Array(2 * frames), count);
    const skip = this.exact && !this.speech ? Math.max(0, delay - first) : 0;
    yield* this.append(samples.subarray(skip), first - delay + skip);
    if (!last) return;
    if (this.speech) {
      const tail = read(new Float32Array(2 * Math.round(source / 2)), rate / 2);
      yield* this.append(tail, this.until - delay, true);
    } else {
      if (delay) {
        const tail = read(new Float32Array(2 * Math.ceil(delay * source / rate)), delay);
        yield* this.append(tail.subarray(Math.max(0, delay - this.until)), Math.max(0, this.until - delay), true);
      }
      const rest = this.used % frame, at = this.until;
      let power = 0;
      for (let i = this.used - rest; i < this.used; i++) power += this.buffer[i] ** 2;
      if (power > rest * 1e-8 || this.voiced && at - rest - this.quiet > this.namedAt) {
        const from = (at - this.used) / rate;
        yield { samples: this.buffer.slice(0, this.used), at, from, start: this.voiced ? Math.max(from, this.start / rate) : (at - rest) / rate, end: at / rate, final: true };
      }
    }
  }

  private accept(window: Window, result: Heard) {
    if ("names" in result) {
      this.names = result;
      this.namedAt = window.at;
    } else this.transcript.accept(window, result);
  }

  async update(block: Sound | null, first: number, count: number, available: () => boolean, infer: (samples: Float32Array) => Promise<Heard>, last = false) {
    if (!this.error) for (const window of this.windows(block, first, count, last)) {
      if (this.exact) this.accept(window, await infer(window.samples));
      else if (!this.pending?.final || window.final || !this.speech) {
        if (this.pending?.final && this.speech) this.skipped = true;
        this.pending = window;
      }
    }
    if (!this.speech && this.pending && this.until - this.pending.at >= rate) this.pending = undefined;
    if (this.pending && !this.running && available()) {
      const window = this.running = this.pending;
      this.pending = undefined;
      infer(window.samples).then(result => this.accept(window, result)).catch(error => {
        this.error = String(error);
        this.pending = undefined;
      }).finally(() => { this.running = undefined; });
    }
    const work = this.running ?? this.pending;
    if (this.names && this.until - this.namedAt >= rate) this.names = undefined;
    const lag = work ? Math.max(0, (this.until - work.at) / rate) : 0;
    const status = this.skipped ? "Missed some speech" : lag >= 0.6 ? lag.toFixed(1) + " s behind" : work ? "Listening…" : this.voiced ? "Listening" : "Quiet";
    const result = this.speech ? this.transcript.value : this.names ?? { names: [], scores: [] };
    return { ...result, status, error: this.error ?? null };
  }
}
