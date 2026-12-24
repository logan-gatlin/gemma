import { array, createSound, gp, instruments, sound, ui, union, variadic } from "@gemma/core";

const width = 212, height = 124, pitch = 31, cone = 56, count = 17, columns = [148, 176];
const quietest = -48;

const steps = level => level > 0 ? Math.max(0, Math.min(count, Math.ceil(count * (1 - 20 * Math.log10(level) / quietest)))) : 0;

function measure({ rate, samples }) {
  const peaks = [0, 0], recent = Math.max(0, samples.length - 2 * Math.round(0.05 * rate)), levels = [0, 0];
  for (let i = 0; i < samples.length; i++) {
    const n = Math.abs(samples[i]), side = i & 1;
    if (n > peaks[side]) peaks[side] = n;
    if (i >= recent && n > levels[side]) levels[side] = n;
  }
  return [...levels.map(steps), ...peaks.map(steps), Math.round(20 * Math.min(1, Math.max(...levels)) ** 0.7) / 20];
}

function driver(p, y, push) {
  const { draw } = p, { linear } = gp, x = cone + 4, lift = 1 + 0.07 * push, cap = 1 + 0.22 * push;
  draw.circle(x, y, cone, { fill: "#20272a", shadow: p.cast(2) });
  draw.circle(x, y, cone - 0.8, { fill: linear("#fbfcf9", "#7c888c") });
  draw.circle(x, y, cone - 5, { fill: "#0c1012" });
  for (let i = 0; i < 4; i++) {
    const a = Math.PI * (0.25 + i / 2);
    p.screw(x + (cone - 2.6) * Math.cos(a), y + (cone - 2.6) * Math.sin(a), 2.4);
  }
  draw.circle(x, y, cone - 6, { fill: linear("#3b4448", "#14191b") });
  draw.circle(x, y, cone - 9.5, { fill: linear("#1a2022", "#4a5458") });
  const r = (cone - 13) * lift;
  draw.circle(x, y, r + 1, { fill: "#080b0c" });
  draw.circle(x, y, r, { fill: linear("#15191b", "#50595c") });
  draw.circle(x, y, r * 0.74, { fill: linear("#1b2022", "#454d50") });
  draw.circle(x, y, 15 * cap, { fill: "#0a0d0e", shadow: { y: 1 + 6 * push, blur: 2 + 8 * push, color: "#000000a0" } });
  draw.circle(x, y, 14 * cap, { fill: linear("#8d979a", "#2a3134") });
  draw.circle(x - 4 * cap, y - 5 * cap, 3.6 * cap, { fill: "#ffffff30" });
}

function meter(p, tall, [left, right, highLeft, highRight]) {
  const { mint, amber, red } = instruments, step = (tall - 22) / (count - 1), dark = "#2b3d41";
  p.well(columns[0] - 12, 0, width - columns[0] + 12, tall);
  [[left, highLeft], [right, highRight]].forEach(([level, high], side) => {
    const bars = {};
    for (let i = 0; i < count; i++) {
      const color = i < level || i === high - 1 ? i > count - 2 ? red : i > count - 5 ? amber : mint : dark;
      bars[color] = (bars[color] ?? "") + `M${columns[side]} ${(tall - 11 - i * step).toFixed(1)}h22`;
    }
    for (const [color, d] of Object.entries(bars)) p.draw.path(d, { stroke: color, strokeWidth: 3.4 });
  });
}

export default {
  name: "Speaker", accent: "#f0a35e",
  description: "Play sounds. Films get them too",
  tags: ["audio", "output", "play", "listen", "device", "headphones", "volume", "meter", "level"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2 6.8v4.4h3L9 14.8V3.2L5 6.8zM11.8 6.4q2 2.6 0 5.2M14 4q3.6 5 0 10"/>
  </svg>`,
  speaker: true,
  config: { device: "" },
  inputs: { sound: variadic(union(sound(), array(sound()))) },
  labels: { inputs: { sound: "Sound" } },
  outputs: {},
  execute({ inputs, config: { device }, play, listen, report }) {
    const sounds = Object.values(inputs).flat().filter(Boolean);
    if (!sounds.length) return {};
    const mixed = createSound("mix", { from: sounds });
    play(mixed, device);
    report(measure(listen(mixed)));
    return {};
  },
  display({ ports, report, config: { device } }) {
    const levels = report ?? [0, 0, 0, 0, 0], names = [...Object.keys(ports), "sound"], tall = Math.max(height, names.length * pitch);
    const panel = instruments.face(width, tall, p => {
      driver(p, tall / 2, levels[4]);
      meter(p, tall, levels);
    });
    const places = names.map((name, i) => [name, tall / 2 + (i - (names.length - 1) / 2) * pitch]);
    return [
      instruments.mount(ui.fixed(width, tall, panel), Object.fromEntries(places)),
      instruments.springKeys([[ui.device("device"), device || "System default"]], { width }),
    ];
  },
};
