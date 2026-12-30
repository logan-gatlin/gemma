import { delta, type Pull, type Sound, type Vector2, all, type Hertz } from "@gemma/core";
import { past } from "@gemma/core/blocks.ts";
import { controlDrag, clamp, plugged } from "@gemma/core/internal.ts";
import { canvas, column, field, moved, plate, row } from "@gemma/ui";
import { axis, highest, levels, lowest, pitch, place, scale } from "./analysis.ts";
import { lamps } from "./meter.ts";

const { abs, max, min, round } = Math;
const bars = 48, edges = scale(bars), rail = 108, keys = ["low", "high"] as const;
const chart = { width: 186, height: 100 }, meter = { width: rail + 7 + chart.width, height: 38, steps: 26, room: 214 };
const room = { x: 10, y: 9, w: chart.width - 20, h: chart.height - 32 };
const part = (hz: number) => clamp(place(hz));

function scope(band: Vector2 | null, shown: readonly number[]) {
  const foot = room.y + room.h, places = (band ?? []).map(part), free = keys.map(key => !plugged(key));
  const from = min(...places), to = max(...places), span = to - from, at = (part: number) => room.x + room.w * part;
  const slide = (i: number, { from: start, dx }: Pull) => {
    if (!free[i]) return;
    if (!dx) return band?.[i];
    const press = (start.x - room.x) / room.w, away = places.map(t => abs(t - press));
    const near = away[0] === away[1] ? (dx < 0 ? 0 : 1) : away[0] < away[1] ? 0 : 1;
    const inside = span < 1 && press > from && press < to && away[near] > min(0.06, span / 4);
    if (!inside && near !== i) return;
    const together = inside && free.every(Boolean);
    const offset = moved(0, dx, 1 / room.w, { min: -(together ? from : places[i]), max: 1 - (together ? to : places[i]) });
    return Number(pitch(places[i] + offset).toPrecision(5));
  };
  return canvas(chart.width, chart.height, p => {
    const onDrag = band && ((by: Pull) => ({ low: slide(0, by), high: slide(1, by) }));
    p.rect(0, 0, chart.width, chart.height, { fill: "glass", onDrag, cursor: "ew-resize" });
    if (band) p.rect(at(from), room.y - 4, max(2, span * room.w), room.h + 4, "#78edcb26");
    axis(p, room.x, foot, room.w);
    const columns = { cable: "", "#5d7f7c": "" };
    shown.forEach((height, i) => {
      const t = (i + 0.5) / bars;
      if (height) columns[t > from && t < to ? "cable" : "#5d7f7c"] += `M${at(t).toFixed(1)} ${foot - 1}v${-height}`;
    });
    for (const [stroke, d] of Object.entries(columns)) if (d) p.path(d, { stroke, width: room.w / bars - 1 });
    places.forEach((t, i) => {
      const x = at(t), y = i ? foot - 6 : room.y + 3;
      p.path([[x, room.y - 4], [x, foot]], { stroke: free[i] ? "hand" : "cable", width: 1.6 });
      p.circle(x, y, 6, { fill: "handle", color: "hand", cursor: "ew-resize", onDrag: controlDrag(keys[i], ({ dx }) => ({
        [keys[i]]: dx ? Number(pitch(moved(t, dx, 1 / room.w, { min: 0, max: 1 })).toPrecision(5)) : band?.[i],
      })) });
    });
  });
}

function gauge(level: number | null) {
  const { width, height, steps, room } = meter, step = room / steps;
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass");
    if (level === null) return void p.show(null, 0, 0, width, height);
    const on = round(level * steps);
    lamps(p, steps, i => i < on, i => `M${(12 + (i + 0.5) * step).toFixed(1)} 11v${height - 22}`, step - 2.4);
    p.show(level, room + 14, 0, width - room - 25, height, { unit: "%", align: "end", size: 16 });
  }).ports({ input: "sound", output: "level" });
}

type Row = {
  /** The sound to measure. */
  sound: Sound | null;
  /** The lowest pitch that counts, in hertz. */
  low: Hertz<0> | null;
  /** The highest pitch that counts, in hertz. */
  high: Hertz<0> | null;
};

type Result = {
  /** How loud it is at this moment, from 0 to 1. */
  level: number | null;
};

export default class SoundLevel {
  static meta = {
    name: "Sound Level", accent: "#f0a35e",
    description: "How loud a sound is, in full or only between two pitches",
    tags: ["audio level", "volume", "amplitude", "meter", "envelope follower", "treble", "beat", "bass", "loudness", "kick", "band", "react", "frequency", "analyze", "analysis", "loud", "louder", "audio reactive"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
      <path d="M3 15v-2.5M7 15V9M11 15V5.5M15 15V3"/>
    </svg>`,
  };
  private heard: (Sound | undefined)[] = [];
  low: Hertz<0> = lowest;
  high: Hertz<0> = highest;

  execute(given: readonly Row[]): Result[] {
    this.heard.length = given.length;
    return given.map(({ sound, low, high }, i) => {
      if (sound) delta();
      const heard = sound && past(this.heard[i], sound, 4096);
      this.heard[i] = heard ?? undefined;
      return { level: !heard || low === null || high === null ? null : levels(heard, [min(low, high), max(low, high)])[0] };
    });
  }

  display({ low, high }: Row) {
    const { outputs, index } = all<SoundLevel>(), level = outputs[index]?.level ?? null;
    const heard = this.heard[index], columns = heard && levels(heard, edges).map(level => round(level * (room.h - 2)));
    const limits = keys.map(key => field(key).width(rail).height(43));
    return plate(gauge(level), row(column(...limits), scope(low === null || high === null ? null : [low, high], columns ?? [])));
  }
}
