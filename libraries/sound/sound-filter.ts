import { choice, gp, input, node, number, output, setting, sound, type Vector2 } from "@gemma/core";
import { glide, next, ramp, standard, stereo, type Ramp } from "@gemma/core/blocks.ts";
import { incoming, settle, type Source } from "./samples.ts";
import { period, soundSpan, clamp, keysOf } from "@gemma/core/internal.ts";
import { canvas, field, moved, plate, type Look } from "@gemma/ui";
import { axis, pitch, place } from "./analysis.ts";

const width = 288, height = 128, rim = 10, top = 9, foot = height - 22, span = width - 2 * rim;
const loudest = 28, range = 76, least = 0.1, most = 20;
const { log10, max, PI, sqrt, tan } = Math;
const passes = {
  Low: () => 1,
  High: (w: number) => w * w,
  Band: (w: number, k: number) => k * w,
  Notch: (w: number) => Math.abs(1 - w * w),
};
type Pass = keyof typeof passes;
const names = keysOf(passes);

const heightOf = (level: number) => top + (foot - top) * clamp((loudest - 20 * log10(max(1e-9, level))) / range);
const warp = (hz: number) => tan(PI * clamp(hz / standard, 1e-6, 0.4999));

function gain(pass: Pass, hz: number, frequency: number, resonance: number) {
  const w = warp(hz) / warp(clamp(frequency, 10, 0.49 * standard)), k = 1 / resonance;
  return passes[pass](w, k) / sqrt((1 - w * w) ** 2 + (k * w) ** 2);
}

function scope(pass: Pass, frequency: number | null, resonance: number | null, sounding: boolean) {
  const zero = heightOf(1), at = clamp(place(max(1, frequency ?? 1)));
  const grip = { cursor: "grab", onDrag: {
    frequency: ({ dx }) => dx ? Number(pitch(moved(at, dx, 1 / span, { min: 0, max: 1 })).toPrecision(5)) : frequency,
    resonance({ dy }) {
      if (!dy || resonance === null) return resonance;
      const db = moved(20 * log10(resonance), -dy, range / (foot - top));
      return clamp(Number((10 ** (db / 20)).toPrecision(4)), least, most);
    },
  } } satisfies Look;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, { fill: "glass", ...grip });
    p.path([[rim, zero], [width - rim, zero]], { stroke: "faint" });
    axis(p, rim, foot, span);
    if (frequency === null || resonance === null) return;
    const around = Array.from({ length: 41 }, (_, i) => at + (i - 20) / 400);
    const steps = [...Array.from({ length: 90 }, (_, i) => i / 89), ...around.filter(t => t >= 0 && t <= 1)].sort((a, b) => a - b);
    const point = (t: number): Vector2 => [rim + span * t, heightOf(gain(pass, pitch(t), frequency, resonance))];
    const points = steps.map(point), [x, y] = point(at);
    p.path(gp.trail([[rim, foot], ...points, [width - rim, foot]], true), sounding ? "#78edcb30" : "#b1c4c41c");
    p.rect(rim, 3, span, foot - 4, {}, () => p.path(points, { stroke: sounding ? "cable" : "quiet", width: 1.8, glow: 3 }));
    p.circle(x, pass === "Notch" ? zero : y, 7, { fill: "handle", color: "hand", ...grip });
  }).ports({ input: "sound", output: "sound" });
}

interface Filter extends Source { hz: Ramp; q: Ramp; held: number[]; pass: Pass }

export default node({
  name: "Sound Filter", accent: "#f0a35e",
  description: "Let only the low, the high or some pitches of a sound through",
  tags: ["audio", "lowpass", "low pass", "equalizer", "highpass", "high pass", "bass", "treble", "bandpass", "band pass", "notch", "cutoff", "resonance", "eq", "muffle", "dull", "bright", "sweep", "wah"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 8.5h4.4c2 0 2.6-4.5 4-4.5 2 0 2.4 7 6 11"/>
  </svg>`,
  settings: { pass: setting(choice(...names), "Low") },
  inputs: {
    sound: input(sound(), null, "The sound to filter."),
    frequency: input(number({ min: 0, unit: "Hz" }), 1000, "The pitch where the filter takes hold, in hertz."),
    resonance: input(number({ min: least, max: most, step: 0.1 }), 0.7, "How strongly the pitches around Frequency stand out."),
  },
  outputs: { sound: output(sound(), "The filtered sound.") },
  execute({ sound, frequency, resonance, pass }, { filter }: { filter?: Filter }) {
    const input = incoming(sound, filter);
    if (!input || frequency === null || resonance === null) return { sound: null, filter: null };
    if (!sound && !filter) return { sound: input.sound, filter: null };
    const { rate, samples: dry } = input.sound, last = filter?.rate === rate ? filter : undefined;
    const { frames, wait } = glide(rate, period(), dry.length / 2, soundSpan(rate).live), samples = stereo(dry.length / 2);
    const hz = ramp(last?.hz, clamp(frequency, 10, 0.49 * rate), frames, wait), q = ramp(last?.q, resonance, frames, wait);
    const held = last?.held.slice() ?? [0, 0, 0, 0];
    for (let i = 0; i < samples.length; i += 2) {
      const kind = i < 2 * wait ? last?.pass ?? pass : pass;
      const g = tan(PI * next(hz) / rate), k = 1 / max(0.05, next(q)), denominator = 1 + g * (g + k);
      for (let side = 0; side < 2; side++) {
        const x = dry[i + side], u = held[side], v = held[side + 2];
        const band = (u + g * (x - v)) / denominator, low = v + g * band;
        held[side] = settle(2 * band - u);
        held[side + 2] = settle(2 * low - v);
        samples[i + side] = kind === "Low" ? low : kind === "High" ? x - k * band - low : kind === "Band" ? k * band : x - k * band;
      }
    }
    const done = input.ended && !held.some(Boolean);
    return { sound: { ...input.sound, samples }, filter: done ? null : { ...input.source, hz, q, held, pass } };
  },
  display: ({ sound, pass, frequency, resonance }) => plate(
    scope(pass, frequency, resonance, sound !== null),
    field("frequency", { step: 1 }), field("resonance"), field("pass", { label: "" }),
  ),
});
