import { number } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { columnOf, createPoints, isColumn, type Data } from "@gemma/graphics/pass.ts";
import { copiedDots, enough, floats, padded, tableOf } from "./dots.ts";
import { linksOnCard, usedOnCard, type Ends } from "./on-card.ts";
import type { Laid } from "./laid.ts";
import type { Lines } from "./shapes.ts";

const { max } = Math;
type Links = Lines["links"];
const columnsOf = (links: Links): Ends => [floats(columnOf(links, "from")), floats(columnOf(links, "to")), links.columns.opacity ? floats(columnOf(links, "opacity")) : null];
const fadesOf = memo((opacity: Data) => isColumn(opacity) ? { faint: true, clear: false } : { faint: opacity.some(n => n < 1), clear: opacity.every(n => n < 1) });

export const linesOf = memo(({ points, links, width }: Lines) => {
  enough(links.length, "lines");
  const { count, position, sizes, paints, faint, clear, least, widest } = tableOf(points), wide = max(0, width), thickness = wide * widest;
  const ends = columnsOf(links), fades = ends[2] ? fadesOf(ends[2]) : { faint: false, clear: false }, { rows = null, args } = links.length ? usedOnCard(ends, count) : {};
  return {
    count: links.length, thickness, line: [wide / 2, count, links.length], faint: faint || fades.faint, clear: clear || fades.clear, least: wide * least,
    columns: { position: null, normal: null, uv: null, face: rows, color: null }, args, wires: [position, sizes, paints, ...ends],
    box: links.length && thickness ? padded(tableOf(points).box, thickness / 2) : null,
  };
});

export function copiedLines({ points, links, width }: Lines, laid: Laid, count: number): Lines {
  const length = count * links.length, { from, to, opacity } = length ? linksOnCard(columnsOf(links), points.length, length) : { from: [], to: [], opacity: [] };
  const fades = links.columns.opacity, kinds = { from: number(), to: number(), ...(fades && { opacity: number() }) };
  return { points: copiedDots(points, laid, count), links: createPoints(kinds, { from, to, ...(fades && { opacity }) }, length), width };
}
