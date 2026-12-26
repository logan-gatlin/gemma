import { array, createSound, instruments, literal, node, output, sound, ui, union, type Heard, type Kind, type Press, type Table, setting, any, input, optional } from "@gemma/core";
import { clamp } from "@gemma/core/internal.ts";
import { loudness } from "./analysis.ts";
import { lamps } from "./meter.ts";

const steps = 30;
const { abs, max, min, round, sqrt } = Math;
const levelAt = (t: number) => 2 * t * t, placeOf = (level: number) => sqrt(max(0, min(2, level)) / 2), whole = placeOf(1);

function peak({ rate, samples }: Heard) {
  let top = 0;
  for (let i = max(0, samples.length - 2 * round(0.05 * rate)); i < samples.length; i++) top = max(top, abs(samples[i]));
  return round(loudness(top) * steps);
}

function strip(level: number | undefined, lit: number, drag?: Press) {
  return instruments.fader({
    at: level === undefined ? undefined : placeOf(level), text: instruments.numberText(level ?? 1, { format: "percentage", places: 0 }), off: !level, mark: whole, drag,
    meter(p, { x, w, meter }) {
      const step = w / steps;
      lamps(p, steps, i => i < lit, i => `M${(x + (i + 0.5) * step).toFixed(1)} ${meter - 2.5}v5`, step - 2);
    },
  });
}

export default node({
  name: "Sound Mix", accent: "#f0a35e",
  description: "Mix sounds, each with a fader of its own",
  tags: ["volume", "audio", "mixer", "fader", "gain", "level", "blend", "combine", "add", "sum", "channel", "desk", "track", "quieter", "louder", "together"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M4 2v14M9 2v14M14 2v14"/><path d="M2.4 11h3.2M7.4 5.5h3.2M12.4 9h3.2" stroke-width="3"/>
  </svg>`,
  types: {} as { report: Table<number>; data: { fade: string } },
  settings: {
    levels: setting(any() as Kind<Table<number>>, {}, "", { check(levels) { if (!Object.values(levels).every(level => level >= 0 && level < Infinity)) throw "Every level is at least 0"; } }),
  },
  inputs: { sound: () => input(optional(array(union(sound(), literal(null)))), null, "A sound to mix in.") },
  outputs: { mixed: output(sound(), "All sounds together.") },
  execute({ inputs, names, config: { levels }, listen, report }) {
    const channels = inputs.sound.map((value, i) => {
      const name = names.sound[i], from = (value ?? []).filter(sound => sound != null);
      return { name, played: from.length > 0, sound: createSound("mix", { from, levels: from.map(() => levels[name] ?? 1) }) };
    });
    report(Object.fromEntries(channels.filter(({ played }) => played).map(({ name, sound }) => [name, peak(listen(sound))])));
    return channels.some(({ played }) => played) ? { mixed: createSound("mix", { from: channels.map(({ sound }) => sound) }) } : null;
  },
  actions: {
    fade({ start: { levels }, connected, data: name, dx, moved }) {
      if (!dx) return {};
      const held = levels[name] ?? 1, from = placeOf(held);
      const level = moved(held, dx, way => levelAt(clamp(from + way / instruments.faderTravel)), { stops: [1] });
      return { levels: { ...Object.fromEntries(Object.entries(levels).filter(([key]) => connected.some(name => name === key))), [name]: level } };
    },
  },
  display({ ports, report, config: { levels } }) {
    const rows = ports.sound.map(({ name }) =>
      ui.ports(strip(levels[name] ?? 1, report?.[name] ?? 0, ui.action("fade", name)), { input: name }));
    return [ui.ports(ui.column([...rows, ui.ports(strip(undefined, 0), { input: "sound" })], { gap: "joined" }), { output: "mixed" })];
  },
});
