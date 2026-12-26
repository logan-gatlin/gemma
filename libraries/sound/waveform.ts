import { array, clamp, input, instruments, node, number, output, sound, ui, type Heard } from "@gemma/core";

const width = 266, lane = 58, rim = 9, longest = 0.1, most = 1000, search = 0.025, calm = 0.0008;
const { abs, floor, max, min, round } = Math;

function begin({ rate, samples }: Heard, frames: number) {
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

export default node({
  name: "Waveform", accent: "#f0a35e",
  description: "The shape of a sound at this moment, as lists for left and right",
  tags: ["audio", "oscilloscope", "scope", "samples", "wave", "signal", "stereo", "lissajous", "visualizer", "draw", "analyze"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.5 9C3 3 5 3 6.5 9s3 6 4.5 0 3.5-6 5.5 0"/>
  </svg>`,
  inputs: {
    sound: input(sound(), null, "The sound to look at."),
    duration: input(number(), 0.02, "How much of the sound the lists hold, in seconds."),
    count: input(number(), 128, "How many values each list has."),
  },
  outputs: {
    left: output(array(number()), "The shape of the left side, as values from -1 to 1."),
    right: output(array(number()), "The shape of the right side, as values from -1 to 1."),
  },
  execute({ inputs: { sound, duration, count }, listen }) {
    const heard = listen(sound);
    if (!heard || duration === null || count === null) return null;
    const points = clamp(floor(count), 1, most), frames = heard.rate * max(0.001, min(longest, duration));
    if (!frames) return { left: Array<number>(points).fill(0), right: Array<number>(points).fill(0) };
    const from = begin(heard, Math.ceil(frames) + 1), step = frames / points;
    return { left: trace(heard.samples, 0, from, step, points), right: trace(heard.samples, 1, from, step, points) };
  },
  display(context) {
    const { left, right } = context.outputs;
    const panel = instruments.face(width, 2 * lane, p => {
      const { mint, grid } = instruments;
      p.well(0, 0, width, 2 * lane);
      if (!left || !right) return p.note("—");
      [left, right].forEach((list, i) => {
        const y = (i + 0.5) * lane, step = (width - 2 * rim) / max(1, list.length - 1);
        p.line(rim, y, width - rim, y, grid, 1);
        const skip = max(1, Math.ceil(list.length / 260));
        const line = list.filter((_, k) => k % skip === 0).map((n, k) => `${(rim + k * skip * step).toFixed(1)} ${(y - (lane / 2 - 6) * max(-1, min(1, n))).toFixed(1)}`);
        p.trace("M" + line.join("L"), mint, 1.6);
      });
      p.line(rim, lane, width - rim, lane, "#0b1416", 1.4);
    });
    return [
      instruments.mount(ui.fixed(width, 2 * lane, panel), { sound: lane }, { left: lane / 2, right: 1.5 * lane }),
      ui.number("duration", { format: "duration", min: 0.001, max: longest }),
      ui.number("count", { format: "integer", min: 1, max: most }),
    ];
  },
});
