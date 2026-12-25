import { array, atMost, choice, createPoints, input, number, output, ui, union } from "@gemma/core";
import { luck } from "./chance.js";
import { solidScreen } from "./copies-screen.js";
import { onlyDots, tableOf } from "./dots.js";
import { pairs } from "./near.js";
import { angles, home, lookAround } from "./orbit.js";
import { placesOf, spot, spots, usable } from "./places.js";
import { portrait } from "./portrait.js";
import { linesShape } from "./shapes.js";

const { max } = Math, modes = ["In order", "Near"], most = 500_000;
const link = { from: number(), to: number() };
const sample = Array.from({ length: 100 }, (_, i) => [0, 1, 2].map(k => 300 * luck(i, k, 0)));

let last;
function chain(length) {
  if (last?.length !== length) last = createPoints(link, { from: Float64Array.from({ length }, (_, i) => i), to: Float64Array.from({ length }, (_, i) => i + 1) }, length);
  return last;
}

const loners = new WeakMap();
function near(places, distance) {
  const { loose, ...ends } = pairs(tableOf(places).position, distance), links = createPoints({ ...link, opacity: number() }, ends);
  loners.set(links, loose);
  return links;
}
function shown(lines) {
  const { points, links } = lines, scale = loners.get(links);
  if (!links.length) return [points];
  return scale ? [lines, createPoints({ ...points.points, scale: number() }, { ...points.columns, scale }, points.length, points)] : [lines];
}

const ready = ({ distance, thickness }, mode) => thickness !== null && (mode !== "Near" || distance !== null);
export function connected(elements, { mode, distance, thickness }) {
  const places = usable(Array.isArray(elements) ? placesOf(elements) : onlyDots(elements)), { length } = places;
  const searched = mode === "Near" && distance > 0 && length > 1;
  if (searched) atMost(length, most, "points");
  const links = searched ? near(places, distance) : chain(mode === "Near" ? 0 : max(0, length - 1));
  return { points: places, links, width: max(0, thickness) };
}

export default {
  name: "Connect",
  description: "Draw lines between points, from each one to the next or between all that are near each other",
  tags: ["line", "lines", "network", "plexus", "proximity", "constellation", "web", "near", "neighbor", "wire", "polyline", "points", "add", "sop", "pop", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <path d="M4 5 13.5 3.5 10.5 10 4.5 14.5 4 5 10.5 10 15 14.5" stroke-opacity=".6"/>
    <g fill="currentColor" stroke="none"><circle cx="4" cy="5" r="1.9"/><circle cx="13.5" cy="3.5" r="1.9"/><circle cx="10.5" cy="10" r="1.9"/><circle cx="4.5" cy="14.5" r="1.9"/><circle cx="15" cy="14.5" r="1.9"/></g>
  </svg>`,
  inputs: {
    points: input(union(spots, array(spot)), null, "The points to join."),
    distance: input(number(), 100, "How far apart two points may be and still be joined."),
    thickness: input(number(), 2, "How thick the lines are."),
  },
  when: { distance: ({ config }) => config.mode === "Near" },
  config: { mode: "Near", view: home },
  view: ["view"],
  validate: { mode: choice(...modes), view: angles },
  outputs: { lines: output(linesShape, "The lines, for Render or Object.") },
  pixels: [],
  execute: ({ inputs: { points, ...inputs }, config: { mode } }) => points && ready(inputs, mode) ? { lines: connected(points, { mode, ...inputs }) } : null,
  preview({ inputs, outputs, config: { mode, view }, connected: wired }) {
    const lines = wired.includes("points") || !ready(inputs, mode) ? outputs.lines : connected(sample, { mode, ...inputs });
    return lines && portrait(shown(lines), view);
  },
  actions: { look: lookAround },
  display(context) {
    const { ports: { points }, preview, error } = context;
    return [ui.column([
      ui.ports(solidScreen(preview, { veiled: !points.connected, error }), { input: "points", output: "lines" }),
      ui.select("mode", { options: modes }),
      ui.number("distance", { min: 0, step: 1 }),
      ui.number("thickness", { min: 0, step: 0.1 }),
    ])];
  },
};
