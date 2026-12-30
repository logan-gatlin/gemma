import type { Hertz, Sound, Table, Vector2 } from "@gemma/core";
import { canvas, field, piano, plate } from "@gemma/ui";
import { keyAt, nodeId, noteName, period, plugged, soundSpan } from "@gemma/core/internal.ts";
import { glide, next, ramp, standard, stereo, type Ramp } from "@gemma/core/blocks.ts";
import { rough } from "./timeline.ts";

const width = 304, height = 100, rim = 10, middle = 42, tall = 27, span = width - 2 * rim, bend = 0.45;
const { log2, max, min, PI, round, sin } = Math;
const waves = {
  Sine(long: number) {
    const steps = max(12, 4 * Math.ceil(long / 10));
    return Array.from({ length: steps }, (_, i) => [(i + 1) / steps, sin(2 * PI * (i + 1) / steps)]);
  },
  Triangle: () => [[0.25, 1], [0.75, -1], [1, 0]],
  Saw: () => [[0.5, 1], [0.5, -1], [1, 0]],
  Square: () => [[0, 1], [0.5, 1], [0.5, -1], [1, -1]],
} satisfies Table<(long: number) => Vector2[]>;
type Wave = keyof typeof waves;
type Shape = Wave | "Noise";
const hiss = Array.from({ length: span / 2 + 1 }, (_, i) => 2 * rough(i) - 1);

const lengthOf = (hz: number) => span / 5 * (440 / max(1, min(24000, hz))) ** bend;

const noteOf = (hz: number) => round(69 + 12 * log2(hz / 440));

function trail(kind: Shape, long: number) {
  if (kind === "Noise") return hiss.map((n, i): Vector2 => [rim + 2 * i, middle - n * tall]);
  const points: Vector2[] = [], cycle = waves[kind](long);
  if (kind !== "Square") points.push([rim, middle]);
  for (let start = 0; start < span; start += long)
    for (const [t, n] of cycle) {
      const x = start + t * long;
      points.push([rim + x, middle - n * tall]);
      if (x > span) return points;
    }
  return points;
}

function scope(wave: Shape, hz: number | null | undefined) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (wave !== "Noise" && hz == null) return void p.show(null, 0, 0, width, height);
    p.path([[rim, middle], [width - rim, middle]], { stroke: "faint" });
    p.rect(rim, 6, span, height - 12, {}, () => p.path(trail(wave, lengthOf(hz ?? 1)), { stroke: "cable", width: 1.6, glow: 3 }));
    if (hz != null && hz >= 16) p.show(noteName(noteOf(hz)), width - rim, height - 14, undefined, undefined, { color: "quiet", size: 12, align: "end" });
  }).ports({ output: "sound", at: middle / height });
}

function corner(phase: number, step: number) {
  if (phase < step) return -((1 - phase / step) ** 2);
  if (phase > 1 - step) return (1 + (phase - 1) / step) ** 2;
  return 0;
}

function sample(wave: Wave, phase: number, step: number) {
  if (step >= 0.5) return 0;
  if (wave === "Sine") return sin(2 * PI * phase);
  if (wave === "Triangle") return 1 - 4 * Math.abs((phase + 0.25) % 1 - 0.5);
  const half = (phase + 0.5) % 1;
  if (wave === "Saw") return 2 * half - 1 - corner(half, step);
  return (phase < 0.5 ? 1 : -1) + corner(phase, step) - corner(half, step);
}

interface Oscillator { wave: Shape; phase?: number; pitch?: Ramp; birth?: number; seed?: number }

type Row = {
  /** How high the tone is, in hertz. */
  frequency: Hertz | null;
};

type Result = {
  /** The tone. */
  sound: Sound | null;
};

export default class Tone {
  static meta = {
    name: "Tone", accent: "#f0a35e",
    description: "A steady tone at a pitch, or noise",
    tags: ["audio", "synth", "oscillator", "sine", "sawtooth", "pitch", "square", "noise", "triangle", "hiss", "wave", "frequency", "hertz", "hz", "beep", "drone", "note", "melody", "chord", "kick", "snare", "hi-hat"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M1.6 9c2.4-7.6 4.9-7.6 7.4 0s5 7.6 7.4 0"/>
    </svg>`,
  };
  wave: Shape = "Sine";
  private oscillators: (Oscillator | undefined)[] = [];

  frequency: Hertz = 440;

  execute(given: readonly Row[]): Result[] {
    const { wave } = this;
    this.oscillators.length = given.length;
    return given.map((row, index) => {
      const frequency = wave === "Noise" ? undefined : row.frequency;
      if (frequency === null) {
        this.oscillators[index] = undefined;
        return { sound: null };
      }
      const previous = this.oscillators[index];
      const { count, live } = soundSpan(standard), { frames, wait } = glide(standard, period(), count, live);
      const samples = stereo(count), pitch = ramp(previous?.pitch, frequency ?? 0, frames, wait);
      let { phase = 0, birth = 0, seed = 0 } = previous ?? {};
      if (wave === "Noise" && !seed) {
        const id = nodeId();
        seed = 0x811c9dc5;
        for (let i = 0; i < id.length; i++) seed = Math.imul(seed ^ id.charCodeAt(i), 0x01000193);
        seed = Math.imul(seed ^ index, 0x9e3779b9) || 1;
      }
      for (let i = 0; i < samples.length; i += 2) {
        let value;
        const kind = i < 2 * wait ? previous?.wave ?? wave : wave, step = max(0, next(pitch)) / standard;
        if (kind === "Noise") {
          seed ^= seed << 13;
          seed ^= seed >>> 17;
          seed ^= seed << 5;
          value = seed / 2147483648;
        } else {
          value = sample(kind, phase, step);
          phase = (phase + step) % 1;
        }
        birth = min(240, birth + 1);
        samples[i] = samples[i + 1] = value * birth / 960;
      }
      this.oscillators[index] = { wave, phase, birth, pitch, seed };
      return { sound: { samples, rate: standard } };
    });
  }

  display(row: Row) {
    const { wave } = this, frequency = wave === "Noise" ? undefined : row.frequency;
    const pitch = frequency != null && frequency >= 1 ? noteOf(frequency) : null;
    const keys = piano(width, pitch === null ? [] : [pitch]);
    if (wave === "Noise") keys.opacity(0.4).hide("frequency");
    else if (!plugged("frequency")) keys.cursor("pointer").onDrag(({ from, dx, dy }) => {
      const note = keyAt(from.x + dx, from.y + dy, width);
      return { frequency: note === pitch ? frequency : Number((440 * 2 ** ((note - 69) / 12)).toPrecision(5)) };
    });
    return plate(scope(wave, frequency), field("wave", { label: "" }), keys, wave !== "Noise" && field("frequency", { min: 0, step: 1 }));
  }
}
