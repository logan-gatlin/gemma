import { any, array, input, node, number, optional, output, setting, sound, typeOf, type Kind, type Sound, type Table } from "@gemma/core";
import { combine, format, overflow, stereo, type Channels } from "@gemma/core/blocks.ts";
import { mustMatch, period, soundSpan } from "@gemma/core/internal.ts";
import { strips, unplugged } from "./samples.ts";
import { canvas, column, moved, plate } from "@gemma/ui";
import { loudness } from "./analysis.ts";
import { lamps, peaks, type Peaks } from "./meter.ts";

const steps = 30, span = 180, rim = 14, width = 290, height = 47, step = span / steps;
const { max, min, round, sqrt } = Math;
const levelAt = (t: number) => 2 * t * t, placeOf = (level: number) => sqrt(max(0, min(2, level)) / 2), whole = placeOf(1);

function levelsOf(sound: Table<unknown>, faders: Table<number>, weights?: readonly (number | null)[] | null) {
  const names = Object.keys(sound);
  if (weights) mustMatch(["Weights", "Sound"], weights, names);
  return Object.fromEntries(names.map((name, i) => [name, weights ? max(0, min(1e300, weights[i] ?? 0)) : faders[name] ?? 1]));
}

function strip(name: string, lit: number, level?: number, faders?: Table<number>) {
  return canvas(width, height, p => {
    p.rect(0, 1, width, height - 2, "glass");
    p.rect(rim - 2, 13, span + 4, 6, { fill: "#070e10", radius: 3 });
    for (const t of [0, 0.25, 0.5, whole, 1]) p.path(`M${rim + span * t} 25v4`, { stroke: t === whole ? "bright" : "faint", width: 1.5 });
    lamps(p, steps, i => i < lit, i => `M${rim + (i + 0.5) * step} 34v5`, step - 2);
    if (level === undefined) return;
    const from = placeOf(level), x = rim + from * span;
    if (!faders) {
      p.path([[rim, 16], [x, 16]], { stroke: "cable", width: 3 });
      p.show(level, 208, 7, width - 216, 33, { unit: "%", color: "cable" });
      return;
    }
    const change = (value: number) => ({ ...faders, [name]: value });
    const slid = (from: number, dx: number) => {
      const at = moved(from, dx, 1 / span, { min: 0, max: 1, stops: [whole] });
      return change(at === whole ? 1 : Number(levelAt(at).toPrecision(4)));
    };
    p.rect(0, 0, span + 2 * rim, height, { cursor: "ew-resize", onDrag: { faders: ({ from, dx }) => slid(0, from.x - rim + dx) } });
    p.rect(x - 8, 4, 16, 24, { fill: "handle", color: "#b8bfbf", radius: 3, cursor: "ew-resize", onDrag: { faders: ({ dx }) => dx ? slid(from, dx) : faders } });
    p.path(`M${x} 8v16`, { stroke: "#804b24", width: 2 });
    p.show(level, 208, 7, width - 216, 33, { id: name, type: number({ min: 0, unit: "%" }), onPress: { faders: ({ value }) => change(value) } });
  }).ports({ input: name });
}

export default node({
  name: "Sound Mix", accent: "#f0a35e",
  description: "Mix sounds, each with a fader of its own",
  tags: ["volume", "audio", "mixer", "fader", "gain", "level", "blend", "combine", "add", "sum", "channel", "desk", "track", "quieter", "louder", "together"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M4 2v14M9 2v14M14 2v14"/><path d="M2.4 11h3.2M7.4 5.5h3.2M12.4 9h3.2" stroke-width="3"/>
  </svg>`,
  settings: {
    faders: setting(any() as Kind<Table<number>>, {}, "", { check(faders) { if (!Object.values(faders).every(level => level >= 0 && level < Infinity)) throw "Every level is at least 0"; } }),
  },
  inputs: {
    sound: () => input(optional(array(sound())), null, "A sound to mix in."),
    weights: input(optional(array(number())), null, "How loud each sound is, instead of the faders."),
  },
  outputs: { mixed: output(sound(), "All sounds together.") },
  execute({ sound, weights, faders }, { channels: previous, history }: { channels?: Channels; history?: Table<Peaks> }) {
    const inputs = weights === null ? [] : strips(sound, levelsOf(sound, faders, weights)).filter(({ parts }) => parts.length);
    const channels: Channels = {}, heard: Record<string, Peaks> = {}, lights: Record<string, number> = {};
    if (!inputs.length) return { mixed: null, history: heard, peaks: lights, channels };
    const layout = format(inputs.flatMap(input => input.parts), previous, soundSpan), { rate, count } = layout, samples = stereo(count);
    const mixed = { rate, samples }, light = (name: string, block: Sound) => {
      const { left, right } = heard[name] = peaks(block, history?.[name], min(round(rate * 0.05), 9600));
      lights[name] = round(loudness(max(left.at(-1) ?? 0, right.at(-1) ?? 0)) * steps);
    };
    for (const { name, parts } of inputs) {
      const block = combine(parts, channels, previous, period(), layout);
      for (let i = 0; i < samples.length; i++) samples[i] += block.samples[i];
      light(name, block);
    }
    unplugged(sound, mixed, channels, previous);
    light("mixed", mixed);
    return { mixed, history: heard, peaks: lights, channels, error: overflow(channels) };
  },
  display({ sound, weights, faders }, { peaks = {} }: { readonly peaks?: Table<number> }) {
    const names = Object.keys(sound), wired = !!typeOf("weights");
    const levels = !wired || weights?.length === names.length ? levelsOf(sound, faders, weights) : {};
    const sum = canvas(width, height, p => {
      const step = (width - 2 * rim) / steps;
      p.rect(0, 1, width, height - 2, "glass");
      lamps(p, steps, i => i < (peaks.mixed ?? 0), i => `M${rim + (i + 0.5) * step} 16v15`, step - 2);
    });
    return plate(column(...names.map(name => strip(name, peaks[name] ?? 0, levels[name], wired ? undefined : levels)), strip("sound", 0)),
      sum.ports({ input: "weights", output: "mixed" }));
  },
});
