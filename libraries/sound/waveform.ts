import { type Sound, type Vector2, all, type Range, type Step, type Seconds } from "@gemma/core";
import { past } from "@gemma/core/blocks.ts";
import { canvas, field, plate } from "@gemma/ui";
import { incoming, type Source } from "./samples.ts";

const width = 266, lane = 58, rim = 9, longest = 0.1, search = 0.025, calm = 0.0008;
const { abs, floor, max, min, round } = Math;

function begin({ rate, samples }: Sound, frames: number) {
  const last = samples.length / 2 - frames, first = max(0, last - round(search * rate)), reach = max(1, round(calm * rate));
  const mid = (i: number) => samples[2 * i] + samples[2 * i + 1];
  let after = 0, before = 0, best = 1e-4, at = last;
  for (let i = 0; i < reach; i++) {
    after += mid(first + i);
    before += mid(max(0, first - 1 - i));
  }
  for (let i = first; i < last; i++) {
    if (mid(i) > 0 && mid(max(0, i - 1)) <= 0 && after - before > best) [best, at] = [after - before, i];
    after += mid(i + reach) - mid(i);
    before += mid(i) - mid(max(0, i - reach));
  }
  return at;
}

function trace(samples: Float32Array, side: number, from: number, step: number, count: number) {
  const value = (i: number) => samples[2 * i + side];
  return Array.from({ length: count }, (_, k) => {
    const first = floor(from + k * step), size = floor(from + (k + 1) * step) - first;
    if (step < 3) {
      const at = from + k * step, i = floor(at);
      return value(i) + (value(i + 1) - value(i)) * (at - i);
    }
    const center = (size - 1) / 2;
    let sum = 0, slope = 0, spread = 0, far = 0;
    for (let i = 0; i < size; i++) {
      const n = value(first + i), away = i - center;
      sum += n; slope += away * n; spread += away * away;
    }
    const mean = sum / size;
    slope /= spread;
    for (let i = 0; i < size; i++) {
      const rest = value(first + i) - mean - slope * (i - center);
      if (abs(rest) > abs(far)) far = rest;
    }
    return mean + far;
  });
}

type Row = {
  /** The sound to look at. */
  sound: Sound | null;
  /** How much of the sound the lists hold, in seconds. */
  window: Seconds<0.001, 0.1> | null;
  /** How many values each list has. */
  count: Range<1, 1000> & Step<1> | null;
};

type Result = {
  /** The shape of the left side, as values from -1 to 1. */
  left: readonly (number | null)[] | null;
  /** The shape of the right side, as values from -1 to 1. */
  right: readonly (number | null)[] | null;
};

export default class Waveform {
  static meta = {
    name: "Waveform", accent: "#f0a35e",
    description: "The shape of a sound at this moment, as lists for left and right",
    tags: ["audio", "oscilloscope", "scope", "samples", "wave", "signal", "stereo", "lissajous", "visualizer", "draw", "analyze"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.5 9C3 3 5 3 6.5 9s3 6 4.5 0 3.5-6 5.5 0"/>
    </svg>`,
  };
  private heard: (Sound | undefined)[] = [];
  private sources: (Source | undefined)[] = [];
  window: Seconds<0.001, 0.1> = 0.02;
  count: Range<1, 1000> & Step<1> = 128;

  execute(given: readonly Row[]): Result[] {
    this.heard.length = given.length;
    this.sources.length = given.length;
    return given.map(({ sound, window, count }, i) => {
      const input = sound && incoming(sound, this.sources[i]);
      const heard = input && past(this.heard[i], input.sound, Math.ceil((longest + search + calm) * input.sound.rate) + 2);
      this.sources[i] = input?.source;
      this.heard[i] = heard ?? undefined;
      if (!heard || window === null || count === null) return { left: null, right: null };
      const points = floor(count), frames = min(heard.rate * window, heard.samples.length / 2 - 2);
      const from = begin(heard, Math.ceil(frames) + 1), step = frames / points;
      return { left: trace(heard.samples, 0, from, step, points), right: trace(heard.samples, 1, from, step, points) };
    });
  }

  display() {
    const { outputs, index } = all<Waveform>();
    const { left, right } = outputs[index] ?? {};
    return plate(
      canvas(width, 2 * lane, p => {
        p.rect(0, 0, width, 2 * lane, "glass");
        if (!left || !right) return void p.show(null, 0, 0, width, 2 * lane);
        p.path([[rim, lane], [width - rim, lane]], { stroke: "#0b1416", width: 1.4 });
        [left, right].forEach((list, i) => {
          const y = (i + 0.5) * lane, step = (width - 2 * rim) / max(1, list.length - 1);
          p.path([[rim, y], [width - rim, y]], { stroke: "faint" });
          const line = list.map((n, k): Vector2 => [list.length === 1 ? width / 2 : rim + k * step, y - (lane / 2 - 6) * max(-1, min(1, n ?? 0))]);
          if (line.length === 1) p.circle(...line[0], 3, "cable");
          else p.path(line, { stroke: "cable", width: 1.6, glow: 3 });
        });
      }).ports({ input: "sound" }).ports({ output: "left", at: 0.25 }).ports({ output: "right", at: 0.75 }),
      field("window"), field("count"),
    );
  }
}
