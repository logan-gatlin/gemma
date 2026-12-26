import { input, instruments, node, number, output, sound, ui, type Vector2 } from "@gemma/core";
import { clamp, filled } from "@gemma/core/internal.ts";
import { axis, highest, levels, lowest, pitch, place, scale } from "./analysis.ts";
import { lamps } from "./meter.ts";

const { abs, max, min, round } = Math;
const bars = 48, edges = scale(bars), rail = 100, row = instruments.jack, keys = ["low", "high"] as const;
const meter = { width: 280, height: 34, steps: 26, room: 206 }, chart = { width: 180, height: 2 * row };
const room = { x: 10, y: 9, w: chart.width - 20, h: chart.height - 26 };

const pitches = number({ min: 0, unit: "Hz" });
const part = (hz: number) => clamp(place(hz));

function scope(band: Vector2 | null, free: readonly boolean[], shown: readonly number[]) {
  const { mint, amber } = instruments, foot = room.y + room.h;
  const ends = (band ?? []).map((hz, i): readonly [number, string] => [room.x + room.w * part(hz), free[i] ? amber : mint]).sort(([a], [b]) => a - b);
  return instruments.face(chart.width, chart.height, p => {
    p.well(0, 0, chart.width, chart.height);
    const [from = 0, to = 0] = ends.map(([at]) => at);
    if (to) p.draw.rect(from, room.y - 4, max(2, to - from), room.h + 4, { fill: "#78edcb26" });
    axis(p, room.x, foot, room.w);
    const columns: Record<string, string> = { [mint]: "", "#5d7f7c": "" }, step = room.w / bars;
    shown.forEach((height, i) => {
      const at = room.x + (i + 0.5) * step;
      if (height) columns[to && at > from && at < to ? mint : "#5d7f7c"] += `M${at.toFixed(1)} ${foot - 1}v${-height}`;
    });
    for (const [color, d] of Object.entries(columns)) if (d) p.draw.path(d, { stroke: color, strokeWidth: step - 1 });
    ends.forEach(([at, color], i) => {
      const side = i ? -1 : 1;
      p.line(at, room.y - 4, at, foot, color, 1.6);
      p.draw.path(`M${at} ${room.y - 4}h${6 * side}l${-6 * side} 7Z`, { fill: color });
    });
  });
}

function gauge(level: number | null) {
  const step = meter.room / meter.steps;
  return instruments.face(meter.width, meter.height, p => {
    p.well(0, 0, meter.width, meter.height);
    if (level === null) return void p.note("—");
    const on = round(level * meter.steps);
    lamps(p, meter.steps, i => i < on, i => `M${(12 + (i + 0.5) * step).toFixed(1)} 11v${meter.height - 22}`, step - 2.4);
    p.number(level, { x: meter.room + 16, width: meter.width - meter.room - 27, size: 15, format: "percentage" });
  });
}

export default node({
  name: "Sound Level", accent: "#f0a35e",
  description: "How loud a sound is, in full or only between two pitches",
  tags: ["audio level", "volume", "amplitude", "meter", "envelope follower", "treble", "beat", "bass", "loudness", "kick", "band", "react", "frequency", "analyze", "analysis", "loud", "louder", "audio reactive"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M3 15v-2.5M7 15V9M11 15V5.5M15 15V3"/>
  </svg>`,
  types: {} as { report: readonly number[] | null },
  inputs: {
    sound: input(sound(), null, "The sound to measure."),
    low: input(pitches, lowest, "The lowest pitch that counts, in hertz."),
    high: input(pitches, highest, "The highest pitch that counts, in hertz."),
  },
  outputs: { level: output(number(), "How loud it is at this moment, from 0 to 1.") },
  execute({ inputs: { sound, low, high }, listen, report }) {
    const heard = listen(sound);
    report(heard && levels(heard, edges).map(level => round(level * (room.h - 2))));
    if (!heard || low === null || high === null) return null;
    return { level: levels(heard, [min(low, high), max(low, high)])[0] };
  },
  actions: {
    slide({ connected, start: values, from, dx, moved }) {
      if (!filled(values, ...keys)) return {};
      const press = (from.x - room.x) / room.w, places = keys.map(key => part(values[key]));
      const away = places.map(at => abs(at - press)), near = away[0] === away[1] ? dx < 0 ? 0 : 1 : away[0] < away[1] ? 0 : 1, long = abs(places[1] - places[0]);
      const inside = long < 1 && press > min(...places) && press < max(...places) && away[near] > min(0.06, long / 4);
      const held = (inside ? keys : [keys[near]]).filter(key => !connected.includes(key)), ends = held.map(key => places[keys.indexOf(key)]);
      const step = (way: number) => max(-min(...ends), min(1 - max(...ends), way / room.w));
      return Object.fromEntries(held.map((key, i) => [key, moved(values[key], dx, way => pitch(ends[i] + step(way)))]));
    },
  },
  display(context) {
    const { ports, outputs, report } = context, { low, high } = instruments.samples(context, keys), band: Vector2 | null = low === null || high === null ? null : [low, high];
    const face = scope(band, keys.map(key => !ports[key].connected), report ?? []);
    if (band) face.cursor("ew-resize").onDrag(!keys.every(key => ports[key].connected) && ui.action("slide"));
    const field = (key: string, i: number) => ui.number(key, {
      width: rail, height: row, inset: 23,
      sign: ({ draw, height }, { color }) => draw.path(i ? `M19 ${height / 2 - 6}h-7l7 8ZM19 ${height / 2 - 6}v14` : `M11 ${height / 2 - 6}h7l-7 8ZM11 ${height / 2 - 6}v14`, { fill: color, stroke: color, strokeWidth: 1.4 }),
    });
    return [
      ui.ports(ui.fixed(meter.width, meter.height, gauge(outputs.level)), { input: "sound", output: "level" }),
      ui.row([ui.column(keys.map(field), { gap: "joined" }), ui.fixed(chart.width, chart.height, face)], { gap: "joined" }),
    ];
  },
});
