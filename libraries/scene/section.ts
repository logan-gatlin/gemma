import type { Vector4 } from "@gemma/core";
import { fill, region, type Border } from "./region.ts";
import { extent, parts, trace, type Part } from "./trace.ts";
import type { Path } from "@gemma/graphics/knots.ts";

export interface Spot { readonly point: number; readonly at: number; readonly u: number; readonly nx: number; readonly ny: number }
export interface Wall { readonly edge?: Border; readonly part: Part; readonly contour: number; readonly backward: boolean; readonly open?: boolean; readonly length: number; readonly stops: Spot[]; number: number; before?: Wall; after?: Wall }
interface Corner { readonly point: number; readonly wall?: Wall; readonly step?: number; readonly twin: number | undefined }
export interface Cap { readonly number: number; readonly loops: readonly (readonly Border[])[]; readonly triangles: readonly number[]; readonly corners: readonly Corner[]; inset(x: number[], y: number[]): Cap }
export type Section = ReturnType<typeof section>;
const { abs, hypot, max, min } = Math;

export function section(path: Path, steps: number, { open = false } = {}) {
  const size = extent(path), all = path.contours.map(contour => parts(trace(contour, steps, size)));
  const rings = all.flatMap((parts, contour) => {
    const sides = parts.flatMap(part => part.stops.slice(1).map((end, i) => ({ part, contour, start: part.stops[i], end })));
    return path.contours[contour].closed && sides.length ? [sides] : [];
  });
  const { cell, x, y, islands } = region(rings.map(sides => sides.map(side => side.start)));
  const walls: Wall[] = [], caps: Cap[] = [], spots = new Map<Border | null | undefined, { readonly wall: Wall; readonly step: number }>();

  const facing = ({ length }: Part, at: number, tx: number, ty: number, backward: boolean) => backward ? { at, u: 1 - at / length, nx: 0 - ty, ny: tx } : { at, u: at / length, nx: ty, ny: 0 - tx };
  function cover(edge: Border) {
    const { from, to, ring, step, ends: [a, b], backward } = edge;
    const { part, contour, start, end } = rings[ring][step], dx = x[b] - x[a], dy = y[b] - y[a];
    const place = (point: number): Spot => {
      const t = point === a ? 0 : point === b ? 1 : ((x[point] - x[a]) * dx + (y[point] - y[a]) * dy) / (dx * dx + dy * dy);
      const mix = (key: "at" | "tx" | "ty") => t === 1 ? end[key] : start[key] + (end[key] - start[key]) * t, long = hypot(mix("tx"), mix("ty"));
      return { point, ...facing(part, mix("at"), mix("tx") / long, mix("ty") / long, backward) };
    };
    return { edge, part, contour, backward, length: part.length, number: 0, stops: [place(from), place(to)] };
  }
  const follows = (a: Wall | undefined, b: Wall) => !!a && a.part === b.part && a.backward === b.backward && abs(a.stops[a.stops.length - 1].at - b.stops[0].at) <= 8 * cell;
  function around(edges: readonly Border[]) {
    const covers = edges.map(cover), first = max(0, covers.findIndex((edge, i) => !follows(covers.at(i - 1), edge))), found: Wall[] = [];
    for (const piece of [...covers.slice(first), ...covers.slice(0, first)]) {
      const last = found.at(-1), wall = last && follows(last, piece) ? last : piece;
      if (wall === last) wall.stops.push(piece.stops[1]);
      else found.push(wall);
      spots.set(piece.edge, { wall, step: wall.stops.length - 2 });
    }
    found.forEach((wall, i) => { wall.before = found.at(i - 1), wall.after = found[(i + 1) % found.length]; });
    walls.push(...found);
    return found;
  }

  const numbers = new Set<number>();
  let spare = path.contours.length;
  for (const { loops, triangles, way } of islands) {
    const [outline] = loops.map(around);
    const own = min(...outline.map(wall => wall.contour)), number = numbers.has(own) ? spare++ : own;
    numbers.add(number);
    const coverCap = ({ triangles, way }: ReturnType<typeof fill>): Cap => {
      const start = way.findIndex(({ edge }) => edge === outline[0].edge);
      const nodes = [...way.slice(start), ...way.slice(0, start)], places = new Map(nodes.map((node, i): [typeof node | undefined, number] => [node, i]));
      const corners = nodes.map(({ p, edge, twin }) => ({ point: p, ...spots.get(edge), twin: places.get(twin) }));
      return { number, loops, triangles, corners, inset: (x, y) => coverCap(fill(loops, x, y)) };
    };
    caps.push(coverCap({ triangles, way }));
  }
  if (open) all.forEach((parts, contour) => {
    if (path.contours[contour].closed) return;
    const found = parts.map((part): Wall => ({
      part, contour, backward: true, open: true, length: part.length, number: 0,
      stops: part.stops.map(({ x: px, y: py, tx, ty, at }) => ({ point: x.push(px) && y.push(py) - 1, ...facing(part, at, tx, ty, true) })).reverse(),
    })).reverse();
    found.forEach((wall, i) => { wall.before = found[i - 1], wall.after = found[i + 1]; });
    walls.push(...found);
  });

  const extra = path.contours.map(({ knots }) => knots.length), start = (wall: Wall) => min(wall.stops[0].at, wall.stops[wall.stops.length - 1].at);
  for (const pieces of Map.groupBy(walls, wall => wall.part).values())
    pieces.sort((a, b) => start(a) - start(b)).forEach((wall, i) => { wall.number = i ? extra[wall.contour]++ : wall.part.knot; });
  let stride = 1000;
  while (stride < max(0, ...extra)) stride *= 10;

  const used = islands.flatMap(({ loops }) => loops[0].map(edge => edge.from));
  const [left, right] = [min, max].map(pick => used.reduce((n, p) => pick(n, x[p]), x[used[0]]));
  const [bottom, top] = [min, max].map(pick => used.reduce((n, p) => pick(n, y[p]), y[used[0]]));
  return {
    x, y, box: used.length ? [left, bottom, right - left, top - bottom] satisfies Vector4 : null, caps, walls, contours: path.contours.length, islands: spare, stride,
  };
}
