import { array, choice, createPoints, input, number, plural, ui, union } from "@gemma/core";
import { luck } from "./chance.js";
import { solidScreen } from "./copies-screen.js";
import { onlyDots, tableOf } from "./dots.js";
import { pairs } from "./near.js";
import { angles, home, lookAround } from "./orbit.js";
import { faultOf, placesOf, spot, spots } from "./places.js";
import { portrait, width } from "./portrait.js";
import { linesShape } from "./shapes.js";

const { max } = Math, modes = ["In order", "Near"], most = 500_000;
const link = { from: number(), to: number() };
const sample = Array.from({ length: 100 }, (_, i) => [0, 1, 2].map(k => 300 * luck(i, k, 0)));

let last;
function chain(length) {
  if (last?.length !== length) last = createPoints(link, { from: Float64Array.from({ length }, (_, i) => i), to: Float64Array.from({ length }, (_, i) => i + 1) }, length);
  return last;
}

export function connected(elements, { mode, distance, width }) {
  const places = Array.isArray(elements) ? placesOf(elements) : onlyDots(elements), fault = faultOf(places), { length } = places;
  if (fault) return { fault };
  const near = mode === "Near" && distance > 0 && length > 1;
  if (near && length > most) return { fault: `At most ${most.toLocaleString("en")} points` };
  const links = near ? createPoints({ ...link, opacity: number() }, pairs(tableOf(places).position, distance)) : chain(mode === "Near" ? 0 : max(0, length - 1));
  return { lines: { points: places, links, width: max(0, width) } };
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
    points: [union(spots, array(spot)), "The points to join."],
    distance: input(number(), 100, "How far apart two points may be and still be joined."),
    width: input(number(), 2, "How thick the lines are."),
  },
  when: { distance: { mode: "Near" } },
  config: { mode: "Near", view: home },
  validate: { mode: choice(...modes), view: angles },
  outputs: { lines: [linesShape, "The lines, for Render or Object."] },
  pixels: [],
  execute({ inputs: { points, distance, width }, config: { mode, view }, connected: wired, report }) {
    if (width === null || mode === "Near" && distance === null) return null;
    const given = points ?? (wired.includes("points") ? null : sample);
    if (!given) return null;
    const { lines, fault } = connected(given, { mode, distance, width });
    report(() => fault ? { fault } : portrait([lines], view));
    return lines && points ? { lines } : null;
  },
  actions: { look: lookAround },
  display(context) {
    const { ports: { points }, report, error } = context;
    return [ui.column([
      ui.ports(ui.readout(points.value && plural(points.value.length, "point"), { width }), { input: "points" }),
      ui.ports(solidScreen(report, { preview: !points.connected, error }), { output: "lines" }),
      ui.select("mode", { options: modes }),
      ui.number("distance", { min: 0, step: 1 }),
      ui.number("width", { min: 0, step: 0.1 }),
    ])];
  },
};
