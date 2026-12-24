import { choice, createSound, input, instruments, number, sound, ui } from "@gemma/core";

const width = 304, height = 108, rim = 10, middle = 47, tall = 27, foot = height - 11, span = width - 2 * rim, nearest = 24;
const lowest = 20, highest = 20000, bend = 0.45;
const { abs, log2, max, min, PI, round, sin } = Math;
const names = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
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
const hiss = Array.from({ length: span / 2 + 1 }, (_, i) => 2 * (abs(sin(127.1 * i + 311.7) * 43758.5453) % 1) - 1);

const lengthOf = hz => span / 5 * (440 / max(1, min(24000, hz))) ** bend;

function noteOf(hz) {
  const note = round(69 + 12 * log2(hz / 440));
  return names[(note % 12 + 12) % 12] + (Math.floor(note / 12) - 1);
}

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

function scope(kind, hz, free) {
  const { mint, amber, low, grid } = instruments;
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    if (kind === null || kind !== "Noise" && hz === null) return void p.note("—");
    const long = lengthOf(hz), end = rim + long;
    p.line(rim, middle, width - rim, middle, grid, 1);
    p.trace("M" + trail(kind, long).map(point => point.split(" ").map(Number)).map(([x, y]) => `${rim + x} ${middle + y}`).join("L"), mint, 1.6);
    if (kind === "Noise") return;
    if (hz >= 16) p.text(width - rim, foot, noteOf(hz), low, 12, "end");
    if (end > width - rim) return;
    const color = free ? amber : low, mark = foot - 4;
    p.line(rim, mark - 6, rim, mark + 2, color, 1.4);
    p.line(end, middle - tall - 5, end, mark + 2, color, 1.4);
    if (long > 14) p.path(`M${rim + 4} ${mark - 2}H${end - 4}M${rim + 6} ${mark - 4}l-2.4 2l2.4 2M${end - 6} ${mark - 4}l2.4 2l-2.4 2`, color, 1.2);
  });
}

export default {
  name: "Tone", accent: "#f0a35e",
  description: "A steady tone at a pitch, or noise",
  tags: ["audio", "oscillator", "synth", "sine", "triangle", "saw", "square", "noise", "hiss", "wave", "pitch", "frequency", "hertz", "hz", "beep", "drone", "note"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.6 9c2.4-7.6 4.9-7.6 7.4 0s5 7.6 7.4 0"/>
  </svg>`,
  inputs: { frequency: input(number(), 440), wave: input(choice(...kinds), "Sine") },
  when: { frequency: { wave: Object.keys(waves) } },
  outputs: { sound: sound() },
  execute({ inputs: { frequency, wave } }) {
    if (wave === "Noise") return { sound: createSound("noise") };
    return wave === null || frequency === null ? null : { sound: createSound("tone", { tone: wave.toLowerCase(), frequency }) };
  },
  actions: {
    stretch({ start, from, dx, shift }) {
      if (!dx) return {};
      const at = max(nearest, from.x * width - rim), long = max(1, at + dx * width * (shift ? 0.1 : 1));
      const hz = max(lowest, start.frequency) * (at / long) ** (1 / bend);
      return { frequency: Number(max(lowest, min(highest, hz)).toPrecision(3)) };
    },
  },
  display(context) {
    const { ports } = context, [hz, wave] = ["frequency", "wave"].map(key => instruments.sample(context, key));
    const free = !ports.frequency.connected, steady = wave !== "Noise";
    const face = scope(wave, hz, free);
    if (free && steady) face.cursor("ew-resize").onDrag(ui.action("stretch"));
    return [
      instruments.mount(ui.fixed(width, height, face), {}, { sound: middle }),
      ui.number("frequency", { unit: "Hz", min: 0, step: 1 }),
      instruments.bank("wave", kinds, { width }),
    ];
  },
};
