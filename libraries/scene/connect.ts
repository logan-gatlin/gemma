import { all, type Range, type Step } from "@gemma/core";
import { field, plate } from "@gemma/ui";
import { atMost, plugged } from "@gemma/core/internal.ts";
import { luck } from "./chance.ts";
import { preview } from "./copies-screen.ts";
import { onlyDots, tableOf } from "./dots.ts";
import { foreseePairs, pairs } from "./near.ts";
import { home } from "./orbit.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { changed, usable, withoutGaps, type Places, type Spots } from "./places.ts";
import { portrait } from "./portrait.ts";
import { linksShape, type Lines } from "./shapes.ts";
import { fromRecord, type Data } from "@gemma/graphics/pass.ts";
import type { Solid } from "./copies.ts";

interface Reach { readonly distance?: number | null; readonly thickness: number | null }
const modes = ["In order", "Near"] as const, most = 500_000;
const sample = Array.from({ length: 100 }, (_, i) => three(k => 300 * luck(i, k, 0)));

let last: Lines["links"] | undefined;
function chain(length: number) {
  if (last?.length !== length) last = fromRecord(linksShape, { length, from: Float64Array.from({ length }, (_, i) => i), to: Float64Array.from({ length }, (_, i) => i + 1) });
  return last;
}

const loners = new WeakMap<object, Data>();
function near(places: Places, distance: number) {
  const { loose, ...ends } = pairs(tableOf(places).position, distance), links = fromRecord(linksShape, { length: ends.from.length, ...ends });
  loners.set(links, loose);
  return links;
}
function shown(lines: Lines): Solid[] {
  const { points, links } = lines, scale = loners.get(links);
  if (!links.length) return [points];
  return scale ? [lines, changed(points, { scale })] : [lines];
}

export function connected(elements: Places, { distance, thickness }: Reach): Lines {
  const places = usable(onlyDots(withoutGaps(elements))), { length } = places;
  const searched = !!distance && length > 1;
  if (distance !== undefined) foreseePairs();
  if (searched) atMost(length, most, "points");
  const links = searched ? near(places, distance) : chain(distance === undefined ? Math.max(0, length - 1) : 0);
  return { points: places, links, width: thickness ?? 0 };
}

type Row = {
  /** The points to join. */
  points: Spots | null;
  /** How far to look for neighbors, with fewer links per point in larger sets. */
  distance: Range<0> | null;
  /** How thick the lines are. */
  thickness: Range<0> & Step<0.1> | null;
};

type Result = {
  /** The lines for Render or Object, with positive opacity on links in use. */
  lines: Lines | null;
};

export default class Connect {
  static meta = {
    name: "Connect",
    description: "Draw lines between points, in order or to a limited number of neighbors per point",
    tags: ["lines", "neighbor", "line", "network", "plexus", "wire", "proximity", "near", "constellation", "web", "polyline", "points", "add", "sop", "pop", "3d"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round">
      <path d="M4 5 13.5 3.5 10.5 10 4.5 14.5 4 5 10.5 10 15 14.5" stroke-opacity=".6"/>
      <g fill="currentColor" stroke="none"><circle cx="4" cy="5" r="1.9"/><circle cx="13.5" cy="3.5" r="1.9"/><circle cx="10.5" cy="10" r="1.9"/><circle cx="4.5" cy="14.5" r="1.9"/><circle cx="15" cy="14.5" r="1.9"/></g>
    </svg>`,
  };
  mode: typeof modes[number] = "Near";
  view = home;
  distance: Range<0> = 100;
  thickness: Range<0> & Step<0.1> = 2;

  private join(points: Places | null, { distance, thickness }: Row) {
    if (!points || thickness === null || this.mode === "Near" && distance === null) return null;
    return connected(points, { thickness, distance: this.mode === "Near" ? distance : undefined });
  }

  execute(given: readonly Row[]): Result[] {
    return given.map(row => ({ lines: this.join(row.points, row) }));
  }

  display(given: Row) {
    const { outputs, index } = all<Connect>(), result = outputs[index], loose = !plugged("points");
    const lines = result && loose ? this.join(sample, given) : result?.lines;
    const picture = lines && portrait(shown(lines), this.view);
    const card = plate(
      preview(this, picture, loose).ports({ input: "points", output: "lines" }),
      field("mode", { label: "" }),
      this.mode === "Near" && field("distance", { step: 1 }),
      field("thickness"),
    );
    return this.mode === "Near" ? card : card.hide("distance");
  }
}
