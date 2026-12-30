import { all, warn, type Several, type Sound, type Table } from "@gemma/core";
import { combine, format, overflow, stereo, type Channels } from "@gemma/core/blocks.ts";
import { loose, mustMatch, number, period, rowKeys, soundSpan, sourceTitle } from "@gemma/core/internal.ts";
import { silence, strips, unplugged, type Sounds } from "./samples.ts";
import { canvas, moved, plate, type Look } from "@gemma/ui";
import { loudness } from "./analysis.ts";
import { lamps, peaks, type Peaks } from "./meter.ts";

const steps = 30, span = 180, rim = 14, width = 322, height = 54, step = span / steps;
const { log10, max, min, round, sqrt } = Math;
const levelAt = (t: number) => 2 * t * t, placeOf = (level: number) => sqrt(max(0, min(2, level)) / 2), whole = placeOf(1);

function levelsOf(names: readonly string[], faders: Table<number>, weights?: readonly (number | null)[] | null) {
  if (weights) mustMatch(["Weights", "Sound"], weights, names);
  return Object.fromEntries(names.map((name, i) => [name, weights ? max(0, min(1e300, weights[i] ?? 0)) : faders[name] ?? 1]));
}

function strip(name: string, index: number, lit: number, solo: string, level?: number, faders?: Table<number>) {
  const alone = solo === name, other = !!solo && !alone;
  return canvas(width, height, p => {
    p.rect(0, 1, width, height - 2, "glass");
    p.show(sourceTitle(name) ?? name, rim - 4, 3, span + 8, 19, { align: "start", size: 13, color: other ? "quiet" : "bright" });
    p.rect(rim - 2, 31, span + 4, 6, { fill: "#070e10", radius: 3 });
    for (const t of [0, 0.25, 0.5, whole, 1]) p.path(`M${rim + span * t} 40v4`, { stroke: t === whole ? "bright" : "faint", width: 1.5 });
    lamps(p, steps, i => i < lit, i => `M${rim + (i + 0.5) * step} 47v3`, step - 2);
    p.rect(width - 39, 10, 30, 34, { fill: alone ? "down" : "key", ...alone && { color: "#ffbb54" }, onPress: { solo: alone ? "" : name } }, () =>
      p.show("S", width - 39, 10, 30, 34, { color: "#17272d" }));
    if (level === undefined) return;
    const from = placeOf(level), x = rim + from * span;
    const db = level > 0 ? round(200 * log10(level)) / 10 : null;
    const change = (value: number) => ({ ...faders, [name]: value });
    if (db === null) p.show("−∞ dB", 205, 10, 74, 34, { color: faders ? "hand" : "cable", ...faders && { onPress: () => ({ faders: change(1) }) } });
    else if (faders) p.show(db, 205, 10, 74, 34, { id: name, type: number({ min: -96, unit: "dB", step: 0.1 }),
      onPress: ({ value }) => ({ faders: change(value <= -96 ? 0 : 10 ** (value / 20)) }) });
    else p.show(db, 205, 10, 74, 34, { unit: "dB", color: "cable" });
    const free = loose("weights"), thumb = (look: Look) => {
      p.rect(x - 8, 23, 16, 22, { fill: "handle", color: "#b8bfbf", radius: 3, opacity: free, ...look });
      p.path(`M${x} 27v14`, { stroke: "#804b24", width: 2, opacity: free });
    };
    if (free < 1) p.path([[rim, 34], [x, 34]], { stroke: "cable", width: 3, opacity: 1 - free });
    if (!faders) {
      if (free) thumb({});
      return;
    }
    const slid = (from: number, dx: number) => {
      const at = moved(from, dx, 1 / span, { min: 0, max: 1, stops: [whole] });
      return change(at === whole ? 1 : Number(levelAt(at).toPrecision(4)));
    };
    p.rect(0, 0, 201, height, { cursor: "ew-resize", onDrag: ({ from, dx }) => ({ faders: slid(0, from.x - rim + dx) }) });
    thumb({ cursor: "ew-resize", onDrag: ({ dx }) => ({ faders: dx ? slid(from, dx) : faders }) });
  }).ports({ input: "sound" + index });
}

function spare() {
  return canvas(width, height, p => {
    p.rect(0, 1, width, height - 2, "glass");
    p.path([[rim, 27], [rim + span, 27]], { stroke: "faint", width: 4 });
  }).ports({ input: "sound" });
}

type Row = {
  /** A sound to mix in. */
  sound: Several<Sounds>;
  /** How loud each sound is, instead of the faders. */
  weights?: readonly (number | null)[] | null;
};

type Result = {
  /** All sounds together. */
  mixed: Sound | null;
};

export default class SoundMix {
  static meta = {
    name: "Sound Mix", accent: "#f0a35e",
    description: "Mix sounds with a fader for each. Press S to hear one alone, then again to hear the rest",
    tags: ["solo", "decibels", "volume", "audio", "mixer", "fader", "gain", "level", "blend", "combine", "add", "sum", "channel", "desk", "track", "quieter", "louder", "together"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M4 2v14M9 2v14M14 2v14"/><path d="M2.4 11h3.2M7.4 5.5h3.2M12.4 9h3.2" stroke-width="3"/>
    </svg>`,
  };
  solo = "";
  faders: Table<number> = {};
  private channels: Channels[] = [];
  private meters: Table<Peaks>[] = [];

  execute(given: readonly Row[]): Result[] {
    const { faders, solo } = this, names = rowKeys("sound");
    this.channels.length = this.meters.length = given.length;
    return given.map(({ sound, weights }, i) => {
      const previous = this.channels[i], history = this.meters[i];
      const levels = levelsOf(names, faders, weights);
      if (solo && Object.hasOwn(levels, solo)) for (const name in levels) if (name !== solo) levels[name] = 0;
      const inputs = weights === null ? [] : strips(sound, names, levels).filter(({ parts }) => parts.length);
      const channels: Channels = {}, heard: Record<string, Peaks> = {};
      this.channels[i] = channels;
      this.meters[i] = heard;
      if (!inputs.length) {
        const ending = previous && Object.values(previous).find(channel => channel.end);
        const mixed = ending ? silence(ending.rate) : null;
        if (mixed) unplugged(mixed, channels, previous);
        return { mixed };
      }
      const layout = { ...format(inputs.flatMap(input => input.parts), previous, soundSpan), fadeEdges: true };
      const { rate, count } = layout, samples = stereo(count);
      const mixed = { rate, samples }, light = (name: string, block: Sound) => {
        heard[name] = peaks(block, history?.[name], min(round(rate * 0.05), 9600));
      };
      for (const { name, parts } of inputs) {
        const block = combine(parts, channels, previous, period(), layout);
        for (let i = 0; i < samples.length; i++) samples[i] += block.samples[i];
        light(name, block);
      }
      unplugged(mixed, channels, previous);
      light("mixed", mixed);
      const error = overflow(channels);
      if (error) warn(error);
      return { mixed };
    });
  }

  display({ weights }: Row) {
    const { faders, solo } = this;
    const meters = this.meters[all<SoundMix>().index];
    const light = (name: string) => {
      const meter = meters?.[name];
      return meter ? round(loudness(max(meter.left.at(-1) ?? 0, meter.right.at(-1) ?? 0)) * steps) : 0;
    };
    const names = rowKeys("sound"), wired = weights !== undefined;
    const levels = !wired || weights?.length === names.length ? levelsOf(names, faders, weights) : {};
    const sum = canvas(width, 42, p => {
      const step = (width - 2 * rim) / steps;
      p.rect(0, 1, width, 40, "glass");
      lamps(p, steps, i => i < light("mixed"), i => `M${rim + (i + 0.5) * step} 13v15`, step - 2);
    });
    const heard = names.includes(solo) ? solo : "";
    const slots = names.map((name, i) => strip(name, i, light(name), heard, levels[name], wired ? undefined : levels));
    slots.push(spare());
    return plate(...slots.map(slot => slot.style({ margin: { top: "0px" } })),
      sum.ports({ input: "weights", output: "mixed" }).style({ margin: { top: "6px" } }));
  }
}
