import { any, array, createSound, input, node, number, optional, output, setting, sound, type Kind, type Table } from "@gemma/core";
import { listen, type Heard } from "@gemma/core/internal.ts";
import { canvas, column, moved, plate, type Look } from "@gemma/ui";
import { loudness } from "./analysis.ts";
import { lamps } from "./meter.ts";

const steps = 30, span = 180, rim = 14, width = 290, height = 47, step = span / steps;
const { abs, max, min, round, sqrt } = Math;
const levelAt = (t: number) => 2 * t * t, placeOf = (level: number) => sqrt(max(0, min(2, level)) / 2), whole = placeOf(1);

function peak({ rate, samples }: Heard) {
  let top = 0;
  for (let i = max(0, samples.length - 2 * round(0.05 * rate)); i < samples.length; i++) top = max(top, abs(samples[i]));
  return round(loudness(top) * steps);
}

function strip(name: string, lit: number, level?: number, levels?: Table<number>) {
  return canvas(width, height, p => {
    p.rect(0, 1, width, height - 2, "glass");
    p.rect(rim - 2, 13, span + 4, 6, { fill: "#070e10", radius: 3 });
    for (const t of [0, 0.25, 0.5, whole, 1]) p.path(`M${rim + span * t} 25v4`, { stroke: t === whole ? "bright" : "faint", width: 1.5 });
    lamps(p, steps, i => i < lit, i => `M${rim + (i + 0.5) * step} 34v5`, step - 2);
    if (level === undefined) return;
    const from = placeOf(level), x = rim + from * span, change = (value: number) => ({ ...levels, [name]: value });
    const grip = { cursor: "ew-resize", onDrag: { levels({ dx }) {
      if (!dx) return levels;
      const at = moved(from, dx, 1 / span, { min: 0, max: 1, stops: [whole] });
      return change(at === whole ? 1 : Number(levelAt(at).toPrecision(4)));
    } } } satisfies Look;
    p.rect(0, 0, span + 2 * rim, height, grip);
    p.rect(x - 8, 4, 16, 24, { fill: "handle", color: "#b8bfbf", radius: 3, ...grip });
    p.path(`M${x} 8v16`, { stroke: "#804b24", width: 2 });
    p.show(level, 208, 7, width - 216, 33, { id: name, type: number({ min: 0, unit: "%" }), onPress: { levels: ({ value }) => change(value) } });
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
    levels: setting(any() as Kind<Table<number>>, {}, "", { check(levels) { if (!Object.values(levels).every(level => level >= 0 && level < Infinity)) throw "Every level is at least 0"; } }),
  },
  inputs: { sound: () => input(optional(array(sound())), null, "A sound to mix in.") },
  outputs: { mixed: output(sound(), "All sounds together.") },
  execute({ sound, levels }) {
    const channels = Object.entries(sound).map(([name, value]) => {
      const from = (value ?? []).filter(sound => sound != null);
      return { name, played: from.length > 0, sound: createSound("mix", { from, levels: from.map(() => levels[name] ?? 1) }) };
    });
    return {
      mixed: channels.some(({ played }) => played) ? createSound("mix", { from: channels.map(({ sound }) => sound) }) : null,
      peaks: Object.fromEntries(channels.filter(({ played }) => played).map(({ name, sound }) => [name, peak(listen(sound))])),
    };
  },
  display({ sound, levels }, { peaks = {} }: { readonly peaks?: Table<number> }) {
    const channels = Object.keys(sound), active = Object.fromEntries(Object.entries(levels).filter(([key]) => Object.hasOwn(sound, key)));
    const strips = channels.map(name => strip(name, peaks[name] ?? 0, levels[name] ?? 1, active));
    return plate(column(...strips, strip("sound", 0)).ports({ output: "mixed" }));
  },
});
