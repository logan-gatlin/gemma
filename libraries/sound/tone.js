import { choice, createSound, input, instruments, number, output, sound, ui } from "@gemma/core";
import { rough } from "./timeline.js";

const width = 304, height = 100, rim = 10, middle = 42, tall = 27, span = width - 2 * rim, bend = 0.45;
const { log2, max, min, PI, round, sin } = Math;
const waves = {
  Sine(long) {
    const steps = max(12, 4 * Math.ceil(long / 10));
    return Array.from({ length: steps }, (_, i) => [(i + 1) / steps, sin(2 * PI * (i + 1) / steps)]);
  },
  Triangle: () => [[0.25, 1], [0.75, -1], [1, 0]],
  Saw: () => [[0.5, 1], [0.5, -1], [1, 0]],
  Square: () => [[0, 1], [0.5, 1], [0.5, -1], [1, -1]],
};
const kinds = [...Object.keys(waves), "Noise"];
const hiss = Array.from({ length: span / 2 + 1 }, (_, i) => 2 * rough(i) - 1);

const lengthOf = hz => span / 5 * (440 / max(1, min(24000, hz))) ** bend;

const noteOf = hz => round(69 + 12 * log2(hz / 440));

function trail(kind, long) {
  if (kind === "Noise") return hiss.map((n, i) => `${2 * i} ${(-n * tall).toFixed(1)}`);
  const points = ["0 0"], round = waves[kind](long);
  for (let start = 0; start < span; start += long)
    for (const [t, n] of round) {
      const x = start + t * long;
      if (x > span) {
        const [before, from] = points.at(-1).split(" ").map(Number);
        points.push(`${span} ${(from + (-n * tall - from) * (span - before) / max(1e-6, x - before)).toFixed(1)}`);
        return points;
      }
      points.push(`${x.toFixed(2)} ${(-n * tall).toFixed(1)}`);
    }
  return points;
}

function scope(kind, hz) {
  const { mint, low, grid } = instruments;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (kind !== "Noise" && hz === null) return void p.note("—");
    const points = trail(kind, lengthOf(hz)).map(point => point.split(" ").map(Number)).map(([x, y]) => `${rim + x} ${middle + y}`);
    p.line(rim, middle, width - rim, middle, grid, 1);
    p.trace("M" + points.join("L"), mint, 1.6);
    if (kind !== "Noise" && hz >= 16) p.text(instruments.noteName(noteOf(hz)), width - rim, height - 10, low, 12, "end");
  });
}

export default {
  name: "Tone", accent: "#f0a35e",
  description: "A steady tone at a pitch, or noise",
  tags: ["audio", "synth", "oscillator", "sine", "saw", "pitch", "square", "noise", "triangle", "hiss", "wave", "frequency", "hertz", "hz", "beep", "drone", "note"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.6 9c2.4-7.6 4.9-7.6 7.4 0s5 7.6 7.4 0"/>
  </svg>`,
  inputs: { frequency: input(number(), 440, "How high the tone is, in hertz.") },
  config: { wave: "Sine" },
  validate: { wave: choice(...kinds) },
  when: { frequency: ({ config }) => config.wave !== "Noise" },
  outputs: { sound: output(sound(), "The tone.") },
  execute({ inputs: { frequency }, config: { wave } }) {
    if (wave === "Noise") return { sound: createSound("noise") };
    return frequency === null ? null : { sound: createSound("tone", { tone: wave.toLowerCase(), frequency }) };
  },
  actions: {
    play({ start, from, dx, dy }) {
      const pitch = instruments.keyAt(from.x + dx, from.y + dy, width);
      return pitch === noteOf(start.frequency) && !dx ? {} : { frequency: Number((440 * 2 ** ((pitch - 69) / 12)).toPrecision(5)) };
    },
  },
  display(context) {
    const { ports, config: { wave } } = context, hz = instruments.sample(context, "frequency");
    const wired = ports.frequency.connected, steady = wave !== "Noise";
    const keys = instruments.piano(width, new Set(steady && hz >= 1 ? [noteOf(hz)] : []), { ink: instruments[wired ? "mint" : "amber"], play: steady && !wired && ui.action("play"), idle: !steady });
    return [
      instruments.mount(ui.fixed(width, height, scope(wave, hz)), {}, { sound: middle }),
      keys,
      ui.number("frequency", { unit: "Hz", min: 0, step: 1 }),
      ui.select("wave", { options: kinds }),
    ];
  },
};
