import { createPoints, number } from "@gemma/core";
import { memo } from "@gemma/graphics/drawing.js";
import { columnOf } from "@gemma/graphics/pass.js";
import { copiedDots, enough, floats, padded, tableOf } from "./dots.js";
import { linksOnCard, usedOnCard } from "./on-card.js";

const { max } = Math, names = ["from", "to", "opacity"];
const columnsOf = links => names.map(name => links.columns[name] ? floats(columnOf(links, name)) : null);
const fadesOf = memo(opacity => opacity.desk ? { faint: true, clear: false } : { faint: opacity.some(n => n < 1), clear: opacity.every(n => n < 1) });

export const linesOf = memo(({ points, links, width }) => {
  enough(links.length, "lines");
  const { count, position, sizes, paints, faint, clear, least, widest } = tableOf(points), wide = max(0, width), thickness = wide * widest;
  const ends = columnsOf(links), fades = ends[2] ? fadesOf(ends[2]) : { faint: false, clear: false }, { rows, args } = links.length ? usedOnCard(ends, count) : {};
  return {
    count: links.length, thickness, line: [wide / 2, count, links.length], faint: faint || fades.faint || !least, clear: clear || fades.clear, least: wide * least,
    columns: { position: null, normal: null, uv: null, face: rows, color: null }, args, wires: [position, sizes, paints, ...ends],
    box: links.length && thickness ? padded(tableOf(points).box, thickness / 2) : null,
  };
});

export function copiedLines({ points, links, width }, drawn, rows, count) {
  const known = names.filter(name => links.columns[name]), length = count * links.length;
  const columns = length ? linksOnCard(columnsOf(links), points.length, length) : { from: [], to: [], opacity: [] }, pick = make => Object.fromEntries(known.map(name => [name, make(name)]));
  return { points: copiedDots(points, drawn, rows, count), links: createPoints(pick(() => number()), pick(name => columns[name]), length), width };
}
