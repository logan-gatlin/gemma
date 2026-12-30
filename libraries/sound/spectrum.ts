import { delta, type Sound, all, type Range, type Step } from "@gemma/core";
import { past } from "@gemma/core/blocks.ts";
import { canvas, field, plate } from "@gemma/ui";
import { axis, levels, scale } from "./analysis.ts";

const width = 266, height = 124, rim = 9, base = 22, room = { w: width - 2 * rim, h: height - rim - base };
const { floor, max } = Math;
const scales = new Map<number, number[]>();

function edgesOf(count: number) {
  let edges = scales.get(count);
  if (!edges) scales.set(count, edges = scale(count));
  return edges;
}

type Row = {
  /** The sound to measure. */
  sound: Sound | null;
  /** How many parts to split the pitches into. */
  count: Range<1, 512> & Step<1> | null;
};

type Result = {
  /** How loud each part is, from 0 to 1, low pitches first. */
  levels: readonly (number | null)[] | null;
};

export default class Spectrum {
  static meta = {
    name: "Spectrum", accent: "#f0a35e",
    description: "How loud a sound is at every pitch, from the lowest to the highest",
    tags: ["audio", "frequency", "fft", "bands", "equalizer", "visualizer", "bars", "bass", "treble", "pitch", "analyze", "react", "analysis"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M2 15V8M5.5 15V3M9 15V6.5M12.5 15v-4.5M16 15v-2"/>
    </svg>`,
  };
  private heard: (Sound | undefined)[] = [];
  count: Range<1, 512> & Step<1> = 32;

  execute(given: readonly Row[]): Result[] {
    this.heard.length = given.length;
    return given.map(({ sound, count }, i) => {
      if (sound) delta();
      const heard = sound && past(this.heard[i], sound, 4096);
      this.heard[i] = heard ?? undefined;
      return { levels: heard && count !== null ? levels(heard, edgesOf(floor(count))) : null };
    });
  }

  display() {
    const { outputs, index } = all<Spectrum>(), levels = outputs[index]?.levels;
    return plate(
      canvas(width, height, p => {
        const foot = rim + room.h;
        p.rect(0, 0, width, height, "glass");
        if (!levels) return void p.show(null, 0, 0, width, height);
        const step = room.w / levels.length, gap = step > 6 ? 2 : step > 3 ? 1 : 0;
        axis(p, rim, foot, room.w);
        p.path([0.25, 0.5, 0.75].map(at => `M${rim} ${rim + at * room.h}h${room.w}`).join(""), { stroke: "faint", width: 0.8 });
        const x = (i: number) => (rim + i * step).toFixed(1), tops = levels.map(n => (foot - max(1.2, (n ?? 0) * room.h)).toFixed(1));
        const bars = gap ? tops.map((top, i) => `M${x(i)} ${foot}V${top}h${(step - gap).toFixed(1)}V${foot}Z`).join("")
          : `M${rim} ${foot}` + tops.map((top, i) => `V${top}H${x(i + 1)}`).join("") + `V${foot}Z`;
        p.path(bars, "cable");
      }).ports({ input: "sound", output: "levels" }),
      field("count"),
    );
  }
}
