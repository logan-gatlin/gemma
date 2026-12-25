import { choice, clamp, createSound, input, instruments, number, sound, ui } from "@gemma/core";
import { axis, pitch, place } from "./analysis.js";

const width = 288, height = 128, rim = 10, top = 9, foot = height - 22, span = width - 2 * rim;
const loudest = 28, range = 76, least = 0.1, most = 20, rate = 48000;
const { log10, max, PI, sqrt, tan } = Math;
const passes = {
  Low: () => 1,
  High: w => w * w,
  Band: (w, k) => k * w,
  Notch: w => Math.abs(1 - w * w),
};
const names = Object.keys(passes);

const heightOf = level => top + (foot - top) * clamp((loudest - 20 * log10(max(1e-9, level))) / range);
const warp = hz => tan(PI * clamp(hz / rate, 1e-6, 0.4999));

function gain(pass, hz, frequency, resonance) {
  const w = warp(hz) / warp(clamp(frequency, 10, 0.49 * rate)), k = 1 / resonance;
  return passes[pass](w, k) / sqrt((1 - w * w) ** 2 + (k * w) ** 2);
}

function scope(pass, frequency, resonance, free, sounding) {
  const { mint, amber, low, grid, glass } = instruments, zero = heightOf(1);
  return instruments.face(width, height, p => {
    p.well(0, 0, width, height);
    p.line(rim, zero, width - rim, zero, grid, 1);
    axis(p, rim, foot, span);
    if (frequency === null || resonance === null) return;
    const at = clamp(place(max(1, frequency))), around = Array.from({ length: 41 }, (_, i) => at + (i - 20) / 400);
    const steps = [...Array.from({ length: 90 }, (_, i) => i / 89), ...around.filter(t => t >= 0 && t <= 1)].sort((a, b) => a - b);
    const tall = steps.map(t => heightOf(gain(pass, pitch(t), frequency, resonance))), silent = i => !(tall[i] < foot);
    const points = steps.map((t, i) => `${(rim + span * t).toFixed(1)} ${tall[i].toFixed(1)}`);
    p.draw.path(`M${rim} ${foot}L${points.join("L")}L${width - rim} ${foot}Z`, { fill: sounding ? "#78edcb30" : "#b1c4c41c" });
    p.trace(points.map((point, i) => silent(i) && silent(i - 1) && silent(i + 1) ? "" : (silent(i - 1) && silent(i) || !i ? "M" : "L") + point).join(""), sounding ? mint : low, 1.8);
    const x = rim + span * at, y = pass === "Notch" ? zero : heightOf(gain(pass, pitch(at), frequency, resonance));
    p.draw.circle(x, y, 6, { fill: glass });
    p.draw.circle(x, y, 4.4, { fill: free ? amber : low });
  });
}

export default {
  name: "Sound Filter", accent: "#f0a35e",
  description: "Let only the low, the high or some pitches of a sound through",
  tags: ["audio", "lowpass", "low pass", "highpass", "high pass", "bandpass", "band pass", "notch", "cutoff", "resonance", "equalizer", "eq", "bass", "treble", "muffle", "dull", "bright", "sweep", "wah"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M1.8 8.5h4.4c2 0 2.6-4.5 4-4.5 2 0 2.4 7 6 11"/>
  </svg>`,
  inputs: { sound: sound(), frequency: input(number(), 1000), resonance: input(number(), 0.7) },
  config: { pass: "Low" },
  validate: { pass: choice(...names) },
  outputs: { sound: sound() },
  execute({ inputs: { sound, frequency, resonance }, config: { pass } }) {
    if (sound === null || frequency === null || resonance === null) return null;
    return { sound: createSound("filter", { pass: pass.toLowerCase(), from: sound, frequency, resonance: clamp(resonance, least, most) }) };
  },
  actions: {
    bend({ start, connected, dx, dy, shift }) {
      const fine = shift ? 0.1 : 1, at = clamp(place(max(1, start.frequency))) + dx * width / span * fine;
      const level = 20 * log10(clamp(start.resonance, least, most)) - dy * height / (foot - top) * range * fine;
      return {
        ...dx && !connected.includes("frequency") && { frequency: Number(pitch(clamp(at)).toPrecision(3)) },
        ...dy && !connected.includes("resonance") && { resonance: Number(clamp(10 ** (level / 20), least, most).toPrecision(2)) },
      };
    },
  },
  display(context) {
    const { ports, config: { pass } } = context, [frequency, resonance] = ["frequency", "resonance"].map(key => instruments.sample(context, key));
    const free = !(ports.frequency.connected && ports.resonance.connected);
    const face = scope(pass, frequency, resonance === null ? null : clamp(resonance, least, most), free, ports.sound.value !== null);
    if (free) face.cursor("grab").onDrag(ui.action("bend"));
    return [
      instruments.mount(ui.fixed(width, height, face), { sound: height / 2 }, { sound: height / 2 }),
      ui.number("frequency", { unit: "Hz", min: 0, step: 1 }),
      ui.number("resonance", { min: least, max: most, step: 0.1 }),
      ui.select("pass", { options: names }),
    ];
  },
};
