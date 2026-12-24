import { region } from "./region.js";
import { extent, parts, trace } from "./trace.js";

const { abs, hypot, max, min } = Math;

export function section(path, steps, { open = false } = {}) {
  const size = extent(path), all = path.contours.map(contour => parts(trace(contour, steps, size)));
  const rings = all.flatMap((parts, contour) => {
    const sides = parts.flatMap(part => part.stops.slice(1).map((end, i) => ({ part, contour, start: part.stops[i], end })));
    return path.contours[contour].closed && sides.length ? [sides] : [];
  });
  const { cell, x, y, islands } = region(rings.map(sides => sides.map(side => side.start)));
  const walls = [], caps = [], spots = new Map();

  const facing = (at, tx, ty, backward) => backward ? { at, nx: 0 - ty, ny: tx } : { at, nx: ty, ny: 0 - tx };
  function cover(edge) {
    const { from, to, ring, step, ends: [a, b], backward } = edge;
    const { part, contour, start, end } = rings[ring][step], dx = x[b] - x[a], dy = y[b] - y[a];
    const place = point => {
      const t = point === a ? 0 : point === b ? 1 : ((x[point] - x[a]) * dx + (y[point] - y[a]) * dy) / (dx * dx + dy * dy);
      const mix = key => t === 1 ? end[key] : start[key] + (end[key] - start[key]) * t, long = hypot(mix("tx"), mix("ty"));
      return { point, ...facing(mix("at"), mix("tx") / long, mix("ty") / long, backward) };
    };
    return { edge, part, contour, backward, stops: [place(from), place(to)] };
  }
  const follows = (a, b) => a.part === b.part && a.backward === b.backward && abs(a.stops.at(-1).at - b.stops[0].at) <= 8 * cell;
  function around(edges) {
    const covers = edges.map(cover), first = max(0, covers.findIndex((edge, i) => !follows(covers.at(i - 1), edge))), found = [];
    for (const piece of [...covers.slice(first), ...covers.slice(0, first)]) {
      if (found.length && follows(found.at(-1), piece)) found.at(-1).stops.push(piece.stops[1]);
      else found.push(piece);
      const wall = found.at(-1);
      spots.set(piece.edge, { wall, step: wall.stops.length - 2 });
    }
    found.forEach((wall, i) => { wall.before = found.at(i - 1), wall.after = found[(i + 1) % found.length]; });
    walls.push(...found);
    return found;
  }

  const numbers = new Set();
  let spare = path.contours.length;
  for (const { loops, triangles, way } of islands) {
    const [outline] = loops.map(around), start = way.findIndex(({ edge }) => edge === outline[0].edge);
    const nodes = [...way.slice(start), ...way.slice(0, start)], places = new Map(nodes.map((node, i) => [node, i]));
    const corners = nodes.map(({ p, edge, twin }) => ({ point: p, ...spots.get(edge), twin: places.get(twin) }));
    const own = min(...outline.map(wall => wall.contour)), number = numbers.has(own) ? spare++ : own;
    numbers.add(number);
    caps.push({ number, triangles, corners });
  }
  if (open) all.forEach((parts, contour) => {
    if (path.contours[contour].closed) return;
    const found = parts.map(part => ({
      part, contour, backward: true, open: true,
      stops: part.stops.map(({ x: px, y: py, tx, ty, at }) => ({ point: x.push(px) && y.push(py) - 1, ...facing(at, tx, ty, true) })).reverse(),
    })).reverse();
    found.forEach((wall, i) => { wall.before = found[i - 1], wall.after = found[i + 1]; });
    walls.push(...found);
  });

  const extra = path.contours.map(({ knots }) => knots.length), start = wall => min(wall.stops[0].at, wall.stops.at(-1).at);
  for (const pieces of Map.groupBy(walls, wall => wall.part).values())
    pieces.sort((a, b) => start(a) - start(b)).forEach((wall, i) => { wall.number = i ? extra[wall.contour]++ : wall.part.knot; });
  let stride = 1000;
  while (stride < max(0, ...extra)) stride *= 10;

  const used = islands.flatMap(({ loops }) => loops[0].map(edge => edge.from));
  const [left, right] = [min, max].map(pick => used.reduce((n, p) => pick(n, x[p]), x[used[0]]));
  const [bottom, top] = [min, max].map(pick => used.reduce((n, p) => pick(n, y[p]), y[used[0]]));
  return {
    x, y, box: used.length ? [left, bottom, right - left, top - bottom] : null, caps,
    walls: walls.map(wall => Object.assign(wall, {
      length: wall.part.length,
      stops: wall.stops.map(({ point, at, nx, ny }) => ({ point, nx, ny, u: wall.backward ? 1 - at / wall.part.length : at / wall.part.length })),
    })),
    contours: path.contours.length, islands: spare, stride,
  };
}
