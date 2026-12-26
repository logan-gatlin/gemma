import { choice, input, node, number, output, ui, setting, typeOf } from "@gemma/core";
import { atMost } from "@gemma/core/internal.ts";
import { luck } from "./chance.ts";
import { solidScreen } from "./copies-screen.ts";
import { onlyDots, tableOf } from "./dots.ts";
import { foreseePairs, pairs } from "./near.ts";
import { lookAround, viewSetting } from "./orbit.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { spotsShape, usable, withoutGaps, type Places } from "./places.ts";
import { portrait } from "./portrait.ts";
import { linesShape, type Lines } from "./shapes.ts";
import { createPoints, type Data } from "@gemma/graphics/pass.ts";
import type { Solid } from "./copies.ts";

interface Reach { readonly distance?: number | null; readonly thickness: number | null }
const modes = ["In order", "Near"] as const, most = 500_000;
const link = { from: number(), to: number() };
const sample = Array.from({ length: 100 }, (_, i) => three(k => 300 * luck(i, k, 0)));

let last: Lines["links"] | undefined;
function chain(length: number) {
  if (last?.length !== length) last = createPoints(link, { from: Float64Array.from({ length }, (_, i) => i), to: Float64Array.from({ length }, (_, i) => i + 1) }, length);
  return last;
}

const loners = new WeakMap<object, Data>();
function near(places: Places, distance: number) {
  const { loose, ...ends } = pairs(tableOf(places).position, distance), links = createPoints({ ...link, opacity: number() }, ends);
  loners.set(links, loose);
  return links;
}
function shown(lines: Lines): Solid[] {
  const { points, links } = lines, scale = loners.get(links);
  if (!links.length) return [points];
  return scale ? [lines, createPoints({ ...points.points, scale: number() }, { ...points.columns, scale }, points.length, points)] : [lines];
}

const ready = ({ distance, thickness }: Reach) => thickness !== null && distance !== null;
export function connected(elements: Places, { distance, thickness }: Reach): Lines {
  const places = usable(onlyDots(withoutGaps(elements))), { length } = places;
  const searched = !!distance && length > 1;
  if (distance !== undefined) foreseePairs();
  if (searched) atMost(length, most, "points");
  const links = searched ? near(places, distance) : chain(distance === undefined ? Math.max(0, length - 1) : 0);
  return { points: places, links, width: thickness ?? 0 };
}

export default node({
  name: "Connect",
  description: "Draw lines between points, from each one to the next or between all that are near each other",
  tags: ["lines", "neighbor", "line", "network", "plexus", "wire", "proximity", "near", "constellation", "web", "polyline", "points", "add", "sop", "pop", "3d"],
  accent: "#8fd0c0",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
    <path d="M4 5 13.5 3.5 10.5 10 4.5 14.5 4 5 10.5 10 15 14.5" stroke-opacity=".6"/>
    <g fill="currentColor" stroke="none"><circle cx="4" cy="5" r="1.9"/><circle cx="13.5" cy="3.5" r="1.9"/><circle cx="10.5" cy="10" r="1.9"/><circle cx="4.5" cy="14.5" r="1.9"/><circle cx="15" cy="14.5" r="1.9"/></g>
  </svg>`,
  settings: { mode: setting(choice(...modes), "Near"), view: viewSetting },
  inputs: ({ mode }) => ({
    points: input(spotsShape, null, "The points to join."),
    ...mode === "Near" && { distance: input(number({ min: 0 }), 100, "How far apart two points may be and still be joined.") },
    thickness: input(number({ min: 0, step: 0.1 }), 2, "How thick the lines are."),
  }),
  outputs: { lines: output(linesShape, "The lines, for Render or Object.") },
  execute: ({ points, distance, thickness }) => ({
    lines: points && ready({ distance, thickness }) ? connected(points, { distance, thickness }) : null,
    picture: ({ distance, thickness, view }, { lines }) => {
      const drawn = typeOf("points") || !ready({ distance, thickness }) ? lines : connected(sample, { distance, thickness });
      return drawn && portrait(shown(drawn), view);
    },
  }),
  actions: { look: event => lookAround(event) },
  display({ ports: { points }, error }, { picture }) {
    return [ui.column([
      ui.ports(solidScreen(picture, { veiled: !points.connected, error }), { input: "points", output: "lines" }),
      ui.select("mode"),
      ui.number("distance", { step: 1 }),
      ui.number("thickness"),
    ])];
  },
});
