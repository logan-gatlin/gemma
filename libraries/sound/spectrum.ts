import { array, clamp, input, instruments, node, number, output, sound, ui } from "@gemma/core";
import { axis, levels, scale } from "./analysis.ts";

const width = 266, height = 124, rim = 9, base = 17, most = 512, room = { w: width - 2 * rim, h: height - rim - base };
const { floor, max } = Math;
const scales = new Map<number, number[]>();

function edgesOf(count: number) {
  let edges = scales.get(count);
  if (!edges) scales.set(count, edges = scale(count));
  return edges;
}

export default node({
  name: "Spectrum", accent: "#f0a35e",
  description: "How loud a sound is at every pitch, from the lowest to the highest",
  tags: ["audio", "frequency", "fft", "bands", "equalizer", "visualizer", "bars", "bass", "treble", "pitch", "analyze", "react", "analysis"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M2 15V8M5.5 15V3M9 15V6.5M12.5 15v-4.5M16 15v-2"/>
  </svg>`,
  inputs: {
    sound: input(sound(), null, "The sound to measure."),
    count: input(number(), 32, "How many parts to split the pitches into."),
  },
  outputs: { levels: output(array(number()), "How loud each part is, from 0 to 1, low pitches first.") },
  execute({ inputs: { sound, count }, listen }) {
    const heard = listen(sound);
    return heard && count !== null ? { levels: levels(heard, edgesOf(clamp(floor(count), 1, most))) } : null;
  },
  display(context) {
    const { outputs } = context, list = outputs.levels;
    const panel = instruments.face(width, height, p => {
      const { mint, grid } = instruments, foot = rim + room.h;
      p.well(0, 0, width, height);
      if (!list) return p.note("—");
      const step = room.w / list.length, gap = step > 6 ? 2 : step > 3 ? 1 : 0, x = (i: number) => (rim + i * step).toFixed(1);
      const tops = list.map(level => (foot - max(1.2, level * room.h)).toFixed(1));
      const bars = gap ? tops.map((top, i) => `M${x(i)} ${foot}V${top}h${(step - gap).toFixed(1)}V${foot}Z`).join("")
        : `M${rim} ${foot}` + tops.map((top, i) => `V${top}H${x(i + 1)}`).join("") + `V${foot}Z`;
      axis(p, rim, foot, room.w);
      p.path([0.25, 0.5, 0.75].map(at => `M${rim} ${rim + at * room.h}h${room.w}`).join(""), grid, 0.8);
      p.draw.path(bars, { fill: mint });
    });
    return [
      ui.ports(ui.fixed(width, height, panel), { input: "sound", output: "levels" }),
      ui.number("count", { format: "integer", min: 1, max: most }),
    ];
  },
});
