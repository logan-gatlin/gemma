import { array, createSound, instruments, literal, output, sound, ui, union, variadic } from "@gemma/core";
import { loudness } from "./analysis.js";
import { lamps } from "./meter.js";

const steps = 30;
const { abs, max, min, round, sqrt } = Math;
const levelAt = t => 2 * t * t, placeOf = level => sqrt(max(0, min(2, level)) / 2), whole = placeOf(1);

function peak({ rate, samples }) {
  let top = 0;
  for (let i = max(0, samples.length - 2 * round(0.05 * rate)); i < samples.length; i++) top = max(top, abs(samples[i]));
  return round(loudness(top) * steps);
}

function strip(level, lit, drag) {
  return instruments.fader({
    at: level === undefined ? undefined : placeOf(level), text: instruments.numberText(level ?? 1, { format: "percentage", places: 0 }), off: !level, mark: whole, drag,
    meter(p, { x, w, meter }) {
      const step = w / steps;
      lamps(p, steps, i => i < lit, i => `M${(x + (i + 0.5) * step).toFixed(1)} ${meter - 2.5}v5`, step - 2);
    },
  });
}

export default {
  name: "Sound Mix", accent: "#f0a35e",
  description: "Mix sounds, each with a fader of its own",
  tags: ["audio", "mixer", "fader", "volume", "gain", "level", "blend", "combine", "add", "sum", "channel", "desk"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M4 2v14M9 2v14M14 2v14"/><path d="M2.4 11h3.2M7.4 5.5h3.2M12.4 9h3.2" stroke-width="3"/>
  </svg>`,
  config: { levels: {} },
  validate: { levels(levels) { if (!Object.values(levels).every(level => level >= 0 && level < Infinity)) throw "Every level is at least 0"; } },
  inputs: { sound: variadic(array(union(sound(), literal(null))), null, "A sound to mix in.") },
  labels: { inputs: { sound: "Sound" } },
  outputs: { sound: output(sound(), "All sounds together.") },
  execute({ inputs, names, config: { levels }, listen, report }) {
    const channels = inputs.sound.map((value, i) => {
      const name = names.sound[i], from = (value ?? []).filter(Boolean);
      return { name, played: from.length > 0, sound: createSound("mix", { from, levels: from.map(() => levels[name] ?? 1) }) };
    });
    report(Object.fromEntries(channels.filter(({ played }) => played).map(({ name, sound }) => [name, peak(listen(sound))])));
    return channels.some(({ played }) => played) ? { sound: createSound("mix", { from: channels.map(({ sound }) => sound) }) } : null;
  },
  actions: {
    fade({ start: { levels }, connected, data: name, dx, moved }) {
      if (!dx) return {};
      const held = levels[name] ?? 1, from = placeOf(held);
      const level = moved(held, dx, way => levelAt(max(0, min(1, from + way / instruments.faderTravel))), { stops: [1] });
      return { levels: { ...Object.fromEntries(Object.entries(levels).filter(([key]) => connected.includes(key))), [name]: level } };
    },
  },
  display({ ports, report, config: { levels } }) {
    const rows = ports.sound.map(({ name }) =>
      ui.ports(strip(levels[name] ?? 1, report?.[name] ?? 0, ui.action("fade", name)), { input: name }));
    return [ui.ports(ui.column([...rows, ui.ports(strip(undefined, 0), { input: "sound" })], { gap: "joined" }), { output: "sound" })];
  },
};
