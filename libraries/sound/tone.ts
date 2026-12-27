import { choice, createSound, input, node, number, output, sound, typeOf, type Table, type Vector2, setting } from "@gemma/core";
import { canvas, field, piano, plate } from "@gemma/ui";
import { keyAt, keysOf, noteName } from "@gemma/core/internal.ts";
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
const kinds = [...keysOf(waves), "Noise"] as const;
const hiss = Array.from({ length: span / 2 + 1 }, (_, i) => 2 * rough(i) - 1);

const lengthOf = (hz: number) => span / 5 * (440 / max(1, min(24000, hz))) ** bend;

const noteOf = (hz: number) => round(69 + 12 * log2(hz / 440));

function trail(kind: Wave | "Noise", long: number) {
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

function scope(wave: Wave | "Noise", hz: number | null | undefined) {
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (wave !== "Noise" && hz == null) return void p.show(null, 0, 0, width, height);
    p.path([[rim, middle], [width - rim, middle]], { stroke: "faint" });
    p.rect(rim, 6, span, height - 12, {}, () => p.path(trail(wave, lengthOf(hz ?? 1)), { stroke: "cable", width: 1.6, glow: 3 }));
    if (hz != null && hz >= 16) p.show(noteName(noteOf(hz)), width - rim, height - 14, undefined, undefined, { color: "quiet", size: 12, align: "end" });
  }).ports({ output: "sound", at: middle / height });
}

export default node({
  name: "Tone", accent: "#f0a35e",
  description: "A steady tone at a pitch, or noise",
  tags: ["audio", "synth", "oscillator", "sine", "sawtooth", "pitch", "square", "noise", "triangle", "hiss", "wave", "frequency", "hertz", "hz", "beep", "drone", "note", "melody", "chord", "kick", "snare", "hi-hat"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.6 9c2.4-7.6 4.9-7.6 7.4 0s5 7.6 7.4 0"/>
  </svg>`,
  settings: { wave: setting(choice(...kinds), "Sine") },
  inputs: ({ wave }) => ({ ...wave !== "Noise" && { frequency: input(number({ unit: "Hz" }), 440, "How high the tone is, in hertz.") } }),
  outputs: { sound: output(sound(), "The tone.") },
  execute({ frequency, wave }) {
    if (frequency === undefined) return { sound: createSound("noise") };
    return frequency === null ? null : { sound: createSound("tone", { tone: wave.toLowerCase() as Lowercase<Wave>, frequency }) };
  },
  display({ frequency, wave }) {
    const pitch = frequency != null && frequency >= 1 ? noteOf(frequency) : null;
    const keys = piano(width, pitch === null ? [] : [pitch]);
    if (wave === "Noise") keys.opacity(0.4);
    else if (!typeOf("frequency")) keys.cursor("pointer").onDrag({
      frequency({ from, dx, dy }) {
        const note = keyAt(from.x + dx, from.y + dy, width);
        return note === pitch && !dx ? undefined : Number((440 * 2 ** ((note - 69) / 12)).toPrecision(5));
      },
    });
    return plate(scope(wave, frequency), field("wave", { label: "" }), keys, wave !== "Noise" && field("frequency", { min: 0, step: 1 }));
  },
});
