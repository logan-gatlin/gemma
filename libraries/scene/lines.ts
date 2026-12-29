import type { Bounds } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { about, drawn, fromRecord, goOn, isColumn, type Column, type Data } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { copiedDots, enough, floats, padded, tableOf } from "./dots.ts";
import { linksOnCard, usedOnCard, type Ends } from "./on-card.ts";
import type { Laid } from "./laid.ts";
import { linksShape, type Lines } from "./shapes.ts";

const { max } = Math;
type Links = Lines["links"];
const columnsOf = (links: Links): Ends => [floats(columnOf(links, "from")), floats(columnOf(links, "to")), about(links).columns.opacity ? floats(columnOf(links, "opacity")) : null];
const fadesOf = memo((opacity: Data) => isColumn(opacity) ? { faint: true, clear: false } : { faint: opacity.some(n => n < 1), clear: opacity.every(n => n < 1) });
const used = memo(({ links, points }: Lines) => {
  const ends = columnsOf(links);
  return { ends, ...links.length && usedOnCard(ends, points.length) };
});

export function visibleLinks(lines: Lines) {
  if (!about(lines.links).columns.opacity) return lines.links.length;
  const { args } = used(lines);
  if (!args) return 0;
  const previous = drawn.last as Column | undefined;
  drawn.last = args;
  const ready = args.isRead || !goOn(true) ? args : previous?.isRead ? previous : null;
  if (!ready) return null;
  const { buffer, byteOffset } = ready.read();
  return new Uint32Array(buffer, byteOffset, 2)[1];
}

export const lineBounds = new WeakMap<Lines["points"], () => Bounds | null>();
export const linesOf = memo((lines: Lines) => {
  const { points, links, width } = lines;
  enough(links.length, "lines");
  const { count, position, sizes, paints, faint, clear, least, widest } = tableOf(points), wide = max(0, width), thickness = wide * widest;
  const { ends, rows = null, args } = used(lines), fades = ends[2] ? fadesOf(ends[2]) : { faint: false, clear: false };
  return {
    count: links.length, thickness, line: [wide / 2, count, links.length], faint: faint || fades.faint, clear: clear || fades.clear, least: wide * least,
    columns: { position: null, normal: null, uv: null, face: rows, color: null }, args, wires: [position, sizes, paints, ...ends],
    get box() {
      const bounds = lineBounds.get(points);
      return links.length && thickness ? padded(bounds ? bounds() : tableOf(points).box, thickness / 2) : null;
    },
  };
});

export function copiedLines({ points, links, width }: Lines, laid: Laid, count: number): Lines {
  const length = count * links.length, { from, to, opacity } = length ? linksOnCard(columnsOf(links), points.length, length) : { from: [], to: [], opacity: [] };
  const fades = about(links).columns.opacity;
  return { points: copiedDots(points, laid, count), links: fromRecord(linksShape, { length, from, to, ...(fades && { opacity }) }), width };
}
