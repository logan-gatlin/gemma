import { input, instruments, number, sound, ui } from "@gemma/core";
import { axis, height as tall, highest, levels, lowest, pitch, place, scale } from "./analysis.js";

const { abs, max, min, round } = Math;
const bars = 48, edges = scale(bars), rail = 100, row = 40, keys = ["low", "high"];
const meter = { width: 280, height: 34, steps: 26, room: 206 }, chart = { width: 180, height: 2 * row };
const room = { x: 10, y: 9, w: chart.width - 20, h: chart.height - 26 };

const part = hz => max(0, min(1, hz > 0 ? place(hz) : 0));
const neat = hz => Number(max(lowest, min(highest, hz)).toPrecision(3));

function scope(low, high, shown) {
  const { mint, amber } = instruments, foot = room.y + room.h, x = hz => room.x + room.w * part(hz);
  return instruments.face(chart.width, chart.height, p => {
    p.well(0, 0, chart.width, chart.height);
    const [from, to] = low === null || high === null ? [0, 0] : [low, high].map(x).sort((a, b) => a - b);
    if (to) p.draw.rect(from, room.y - 4, max(2, to - from), room.h + 4, { fill: "#78edcb26" });
    axis(p, room.x, foot, room.w);
    const columns = { [mint]: "", "#5d7f7c": "" }, step = room.w / bars;
    shown.forEach((height, i) => {
      const at = room.x + (i + 0.5) * step;
      if (height) columns[to && at > from && at < to ? mint : "#5d7f7c"] += `M${at.toFixed(1)} ${foot - 1}v${-height}`;
    });
    for (const [color, d] of Object.entries(columns)) if (d) p.draw.path(d, { stroke: color, strokeWidth: step - 1 });
    if (to) for (const [at, side] of [[from, 1], [to, -1]]) {
      p.line(at, room.y - 4, at, foot, amber, 1.6);
      p.draw.path(`M${at} ${room.y - 4}h${6 * side}l${-6 * side} 7Z`, { fill: amber });
    }
  });
}

function gauge(level, note) {
  const { mint, amber, red } = instruments, step = meter.room / meter.steps;
  return instruments.face(meter.width, meter.height, p => {
    p.well(0, 0, meter.width, meter.height);
    if (level === null) return void p.note(note);
    const marks = {}, on = round(tall(level) * meter.steps);
    for (let i = 0; i < meter.steps; i++) {
      const color = i >= on ? "#2b3d41" : i > meter.steps - 3 ? red : i > meter.steps - 7 ? amber : mint;
      marks[color] = (marks[color] ?? "") + `M${(12 + (i + 0.5) * step).toFixed(1)} 11v${meter.height - 22}`;
    }
    for (const [color, d] of Object.entries(marks)) p.draw.path(d, { stroke: color, strokeWidth: step - 2.4 });
    p.number(level, { x: meter.room + 16, width: meter.width - meter.room - 27, size: 15, slots: 1, token: level.toFixed(2) });
  });
}

export default {
  name: "Level", accent: "#f0a35e",
  description: "How loud a sound is, in full or only between two pitches",
  tags: ["audio", "volume", "loudness", "amplitude", "meter", "envelope", "follower", "bass", "treble", "beat", "kick", "band", "frequency", "analyze", "react"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round">
    <path d="M3 15v-2.5M7 15V9M11 15V5.5M15 15V3"/>
  </svg>`,
  inputs: { sound: sound(), low: input(number(), lowest), high: input(number(), highest) },
  outputs: { level: number() },
  execute({ inputs: { sound, low, high }, listen, report }) {
    const heard = listen(sound);
    report(heard && levels(heard, edges).map(level => round(tall(level) * (room.h - 2))));
    if (!heard || low === null || high === null) return null;
    return { level: levels(heard, [min(low, high), max(low, high)])[0] };
  },
  actions: {
    slide({ start, connected, inputs, from, dx, shift }) {
      if (!dx) return {};
      const values = { ...start, ...Object.fromEntries(connected.map(key => [key, inputs[key]])) };
      if (keys.some(key => values[key] === null)) return {};
      const press = (from.x * chart.width - room.x) / room.w, places = keys.map(key => part(values[key]));
      const away = places.map(at => abs(at - press)), near = away[0] === away[1] ? dx < 0 ? 0 : 1 : away[0] < away[1] ? 0 : 1;
      const inside = press > min(...places) && press < max(...places) && away[near] > min(0.06, abs(places[1] - places[0]) / 4);
      const travel = dx * chart.width / room.w * (shift ? 0.1 : 1), held = (inside ? keys : [keys[near]]).filter(key => !connected.includes(key));
      const ends = held.map(key => places[keys.indexOf(key)]), step = max(-min(...ends), min(1 - max(...ends), travel));
      return Object.fromEntries(held.map((key, i) => [key, neat(pitch(ends[i] + step))]));
    },
  },
  display(context) {
    const { ports, output, report } = context, [low, high] = keys.map(key => instruments.sample(context, key));
    const face = scope(low, high, report ?? []);
    if (low !== null && high !== null && !keys.every(key => ports[key].connected)) face.cursor("ew-resize").onDrag(ui.action("slide"));
    const field = (key, i) => ui.ports(instruments.numberFace(context, key, {
      width: rail, height: row, inlineEntry: true, min: 0,
    }, (p, { value, color, entry }) => {
      p.well(0, 0, rail, row);
      if (!entry) p.draw.path(i ? "M19 13h-7l7 8ZM19 13V27" : "M11 13h7l-7 8ZM11 13V27", { fill: instruments.amber, stroke: instruments.amber, strokeWidth: 1.4 });
      p.number(value, { x: entry ? 9 : 25, width: rail - (entry ? 18 : 34), size: 14, slots: 1, compact: true, color, entry, digits: 5, unit: "Hz" });
    }), { input: key });
    return [
      ui.ports(ui.fixed(meter.width, meter.height, gauge(output("level"), instruments.lacking(ports) ?? "—")), { input: "sound", output: "level" }),
      ui.row([ui.column(keys.map(field), { gap: "joined" }), ui.fixed(chart.width, chart.height, face)], { gap: "joined" }),
    ];
  },
};
