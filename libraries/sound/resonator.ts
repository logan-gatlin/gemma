import type { Pull, Sound, Range, Step, Unit, Hertz, Seconds } from "@gemma/core";
import { standard, stereo } from "@gemma/core/blocks.ts";
import { clamp, loose, number, plugged } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, steady } from "@gemma/ui";
import { axis, pitch, place } from "./analysis.ts";
import { incoming, settle, type Source } from "./samples.ts";
import { viewOf } from "./timeline.ts";

const { abs, cos, max, min, PI, sin, sqrt } = Math;
type Tone = { frequency: Hertz<1> & Step<1>; gain: Step<0.00001>; decay: Seconds<0.01, 60> & Step<0.01> };
const bronze = [
  { frequency: 110, gain: 0.008, decay: 2.7 },
  { frequency: 277, gain: -0.0065, decay: 1.55 },
  { frequency: 515, gain: 0.0045, decay: 2.1 },
  { frequency: 862, gain: 0.00375, decay: 1.25 },
  { frequency: 1504, gain: -0.003, decay: 0.64 },
  { frequency: 2680, gain: 0.00225, decay: 0.86 },
  { frequency: 4325, gain: 0.0015, decay: 0.32 },
];

type Modes = readonly (Tone | null)[];
interface Bank extends Source { modes: Modes; pitch: number; ring: number; poles: Float64Array }
const stride = 8;

function same(a: Tone | null, b: Tone | null) {
  return a === b || a?.frequency === b?.frequency && a?.decay === b?.decay && a?.gain === b?.gain;
}

function shifted(bank: Bank, modes: Modes) {
  const old = bank.modes, order: number[] = [];
  let head = 0, tail = 0;
  while (head < min(old.length, modes.length) && same(old[head], modes[head])) order.push(head++);
  while (tail + head < min(old.length, modes.length) && same(old[old.length - 1 - tail], modes[modes.length - 1 - tail])) tail++;
  for (let i = head; i < modes.length - tail; i++) order.push(i < old.length - tail ? i : -1);
  for (let i = old.length - tail; i < old.length; i++) order.push(i);
  for (let i = modes.length - tail; i < old.length - tail; i++) order.push(i);
  for (let i = old.length; i < bank.poles.length / stride; i++) order.push(i);
  return order;
}

function resonate(dry: Float32Array, wet: Float32Array, rate: number, modes: Modes, pitch: number, ring: number, last?: Bank) {
  const order = last && last.modes.length !== modes.length ? shifted(last, modes) : null;
  const old = last?.poles, poles = new Float64Array(order ? order.length * stride : old?.length ?? modes.length * stride);
  const tune = 2 * PI / rate, frames = Math.round(rate * 0.005);
  let length = modes.length * stride, unchanged = !!last && !order;
  for (let i = 0, to = 0; to < poles.length; i++, to += stride) {
    const from = order?.[i] ?? i, at = from * stride, mode = modes[i];
    const active = !!mode && mode.frequency * pitch < rate / 2 && mode.frequency > 0 && mode.decay > 0;
    const previous = old && from >= 0 && old[at + 4] ? old : null;
    const kept = !!last && same(last.modes[from], mode);
    unchanged &&= kept;
    if (!active && !previous) continue;
    let x = previous?.[at] ?? 0, y = previous?.[at + 1] ?? 0;
    let left = previous?.[at + 2] ?? 0, right = previous?.[at + 3] ?? 0;
    const hz = active ? mode.frequency * pitch : previous![at + 4];
    const gain = active ? mode.gain * standard / rate : 0;
    const changed = !kept || last.pitch !== pitch || last.ring !== ring;
    let remaining = previous ? changed ? frames : previous[at + 7] : 0;
    const radius = active && (!previous || changed || remaining) ? 0.001 ** (1 / (rate * mode.decay * ring)) : previous![at + 5];
    let j = 0, h = hz, r = radius, g = gain;
    if (remaining) {
      h = previous![at + 4];
      r = previous![at + 5];
      g = previous![at + 6];
      for (; j < dry.length && remaining; j += 2, remaining--) {
        h += (hz - h) / remaining;
        r += (radius - r) / remaining;
        g += (gain - g) / remaining;
        const c = r * cos(tune * h), s = r * sin(tune * h);
        const a = x * c - left * s + dry[j], b = y * c - right * s + dry[j + 1];
        left = x * s + left * c;
        right = y * s + right * c;
        x = a;
        y = b;
        wet[j] += g * left;
        wet[j + 1] += g * right;
      }
    }
    if (!active && !remaining) continue;
    const c = radius * cos(tune * hz), s = radius * sin(tune * hz);
    for (; j < dry.length; j += 2) {
      const a = x * c - left * s + dry[j], b = y * c - right * s + dry[j + 1];
      left = x * s + left * c;
      right = y * s + right * c;
      x = a;
      y = b;
      wet[j] += gain * left;
      wet[j + 1] += gain * right;
    }
    poles[to] = settle(x);
    poles[to + 1] = settle(y);
    poles[to + 2] = settle(left);
    poles[to + 3] = settle(right);
    poles[to + 4] = h;
    poles[to + 5] = r;
    poles[to + 6] = g;
    poles[to + 7] = remaining;
    length = max(length, to + stride);
  }
  return { modes: unchanged ? last!.modes : modes, pitch, ring, poles: poles.subarray(0, length) };
}

const width = 296, height = 151, foot = height - 23, rim = 14, span = width - 2 * rim, reach = foot - 22;
const precise = (n: number) => Number(n.toPrecision(5));

function bars(modes: readonly (Tone | null)[], selected: number, scale: number, ring: number, select: (i: number) => void) {
  const view = steady(viewOf(modes.reduce((n, mode) => max(n, (mode?.decay ?? 0) * ring), 0), 4));
  const at = (x: number, y: number) => ({
    frequency: precise(max(1, pitch(clamp((x - rim) / span)) / scale)),
    decay: precise(clamp(view * clamp((foot - 9 - y) / reach) ** 2 / ring, 0.01, 60)),
  });
  const driven = plugged("modes"), free = loose("modes");
  const graph = canvas(width, height, p => {
    p.rect(0, 0, width, height, driven ? "glass" : { fill: "glass", cursor: "DragCopy", onDrag: ({ from, dx, dy }) => {
      select(modes.length);
      return { modes: [...modes, { ...at(from.x + dx, from.y + dy), gain: 0.005 }] };
    } });
    axis(p, rim, foot, span);
    for (const fraction of [0.5, 1]) {
      const y = foot - 9 - reach * fraction;
      p.path([[rim + 28, y], [width - rim, y]], { stroke: "faint", opacity: 0.45 });
      p.show(view * fraction ** 2, rim - 5, y, undefined, undefined, { align: "start", size: 10, unit: "s", color: "quiet" });
    }
    modes.forEach((mode, i) => {
      if (!mode) return;
      const x = rim + span * clamp(place(mode.frequency * scale)), y = foot - 9 - reach * sqrt(clamp(mode.decay * ring / view));
      const color = mode.gain < 0 ? "#88c9ff" : "#ffc875", w = 1 + min(5, 50 * sqrt(abs(mode.gain)));
      p.rect(x - w / 2, y, w, foot - y, { fill: color, radius: w / 2, opacity: mode.gain ? 1 : 0.25 });
      if (selected === i) p.circle(x, y, 10, { stroke: color, width: 1.5 });
      p.circle(x, y, 6, { fill: "handle", color, opacity: free });
      if (free < 1) p.circle(x, y, 3, { fill: "cable", opacity: 1 - free });
      if (driven) {
        p.rect(x - 9, y - 10, 18, foot - y + 12, { onPress: () => select(i) });
        return;
      }
      function shift({ dx, dy }: Pull) {
        if (!mode || !dx && !dy) return modes;
        const point = at(moved(x, dx, 1), moved(y, dy, 1));
        return modes.with(i, { frequency: dx ? point.frequency : mode.frequency, decay: dy ? point.decay : mode.decay, gain: mode.gain });
      }
      p.rect(x - 9, y - 10, 18, foot - y + 12, { cursor: "grab", onDrag: by => { select(i); return { modes: shift(by) }; },
        onRightPress: () => { select(max(0, i - 1)); return { modes: modes.toSpliced(i, 1) }; } });
    });
  });
  return graph.ports({ input: "strike", output: "sound" });
}

type Row = {
  /** A tap or other sound to set the tones ringing. */
  strike: Sound | null;
  /** Click to add, drag to tune and right-click to remove tones (Hz, signed gain, seconds to −60 dB). */
  modes: readonly (Tone | null)[] | null;
  /** Multiply every frequency by this much. */
  pitch: Range<0.01, 16> & Step<0.01> & Unit<"×"> | null;
  /** Multiply every decay time by this much. */
  ring: Range<0.01, 16> & Step<0.01> & Unit<"×"> | null;
};

type Result = {
  /** The ringing alone, without the original strike. */
  sound: Sound | null;
};

export default class Resonator {
  static meta = {
    name: "Resonator", accent: "#f0a35e",
    description: "Strike a set of ringing tones, each with its own pitch, strength and decay",
    tags: ["sound", "audio", "metal", "wood", "glass", "bell", "modal", "resonance", "percussion", "synthesis", "chime", "modes"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round">
      <path d="M3 14V7m4 7V3m4 11V6m4 8v-4"/>
    </svg>`,
  };
  selected: Range<0> & Step<1> = 0;
  private banks: (Bank | undefined)[] = [];
  modes: readonly (Tone)[] = bronze;
  pitch: Range<0.01, 16> & Step<0.01> & Unit<"×"> = 1;
  ring: Range<0.01, 16> & Step<0.01> & Unit<"×"> = 1;

  execute(given: readonly Row[]): Result[] {
    this.banks.length = given.length;
    return given.map(({ strike, modes, pitch, ring }, index) => {
      const bank = this.banks[index];
      const input = incoming(strike, bank, "strike");
      if (!input || pitch === null || ring === null || modes === null) {
        this.banks[index] = undefined;
        return { sound: null };
      }
      if (!strike && !bank) return { sound: input.sound };
      const { rate, samples: dry } = input.sound, samples = stereo(dry.length / 2);
      const state = resonate(dry, samples, rate, modes, pitch, ring, bank?.rate === rate ? bank : undefined);
      const done = input.ended && !state.poles.some((v, i) => i % stride < 4 && v !== 0);
      this.banks[index] = done ? undefined : { ...input.source, ...state };
      return { sound: { ...input.sound, samples } };
    });
  }

  display({ modes, pitch, ring }: Row) {
    const i = min(this.selected, (modes?.length ?? 0) - 1), mode = modes?.[i];
    const values = canvas(width, 31, p => {
      if (!mode || !modes || pitch === null || ring === null) return p.show(null, 0, 0, width, 31);
      const wired = plugged("modes");
      p.show(precise(mode.frequency * pitch), 0, 0, 102, 31, wired ? { unit: "Hz", color: "cable" } : {
        id: "frequency", type: number({ unit: "Hz", min: pitch, step: 1 }),
        onPress: ({ value }) => ({ modes: modes.with(i, { ...mode, frequency: value / pitch }) }),
      });
      if (wired) p.show(`Gain  ${precise(mode.gain)}`, 107, 0, 92, 31, { size: 13, color: "cable" });
      else p.show(mode.gain, 107, 0, 92, 31, { type: `modes.${i}.gain`, label: "Gain" });
      p.show(precise(mode.decay * ring), 204, 0, 92, 31, wired ? { unit: "s", color: "cable" } : {
        id: "decay", type: number({ unit: "s", min: 0.01 * ring, max: 60 * ring, step: 0.01 }),
        onPress: ({ value }) => ({ modes: modes.with(i, { ...mode, decay: value / ring }) }),
      });
    });
    return plate(bars(modes ?? [], i, pitch ?? 1, ring ?? 1, i => { this.selected = i; }), values.ports({ input: "modes" }), field("pitch"), field("ring"));
  }
}
