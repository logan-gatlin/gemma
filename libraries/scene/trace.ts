import { bounds } from "@gemma/graphics";
import { pointAt, ruler, segments, straight, tangentAt, type Contour, type Path, type Side } from "@gemma/graphics/knots.ts";

interface Stop { x: number; y: number; tx: number; ty: number; readonly at: number }
type Ruler = ReturnType<typeof ruler>;
interface Stretch { readonly knot: number; readonly start: number; readonly ruler: Ruler; readonly stops: Stop[]; corner: boolean }
export interface Track { readonly closed: boolean; readonly length: number; readonly sides: readonly Stretch[] }
export interface Part { readonly knot: number; length: number; readonly stops: Stop[] }
const { PI, abs, atan2, ceil, hypot, max, sqrt } = Math;
export const largest = 1e30;
const smooth = 0.9995;
const probes = 24;

export const fits = (path: Path) => !bounds(path)?.some(n => abs(n) > largest);
export function fitting(path: Path) {
  if (!fits(path)) throw "The path is too large";
  return path;
}
export function extent(path: Path) {
  const box = bounds(fitting(path));
  return box ? max(box[2] - box[0], box[3] - box[1]) : 0;
}

function cuts(side: Side, length: number, steps: number, size: number) {
  if (straight(side)) return [0, length];
  const step = 2 * PI / steps, tolerance = size * step * step / 12, cost = [0], way = [0];
  let from = pointAt(side, 0), heading = tangentAt(side, 0);
  for (let i = 0; i < probes; i++) {
    const to = pointAt(side, (i + 1) / probes), next = tangentAt(side, (i + 1) / probes);
    const turn = abs(atan2(heading[0] * next[1] - heading[1] * next[0], heading[0] * next[0] + heading[1] * next[1]));
    const chord = hypot(to[0] - from[0], to[1] - from[1]);
    cost.push(cost[i] + max(turn / step, sqrt(turn * chord / (8 * tolerance))));
    way.push(way[i] + chord);
    from = to, heading = next;
  }
  const n = max(1, ceil(cost[probes] - 1e-6)), places = [0];
  for (let i = 0, k = 1; k < n; k++) {
    const target = cost[probes] * k / n;
    while (cost[i + 1] < target) i++;
    places.push((way[i] + (way[i + 1] - way[i]) * (target - cost[i]) / (cost[i + 1] - cost[i])) / way[probes] * length);
  }
  return [...places, length];
}

export function stopAt(ruler: Ruler, at: number): Stop {
  const { position: [x, y], tangent: [tx, ty] } = ruler.at(at) as NonNullable<ReturnType<Ruler["at"]>>;
  return { x, y, tx, ty, at };
}

export function trace(contour: Contour, steps: number, size: number): Track {
  const { closed, knots } = contour, sides: Stretch[] = [];
  let length = 0;
  segments(contour).forEach((side, knot) => {
    const way = ruler({ closed: false, knots: [knots[knot], knots[(knot + 1) % knots.length]] });
    if (!(way.length > 0)) return;
    const stops = cuts(side, way.length, steps, size).map(at => stopAt(way, at));
    sides.push({ knot, start: length, ruler: way, stops, corner: true });
    length += way.length;
  });
  sides.forEach((side, i) => {
    const end = (sides[i - 1] ?? (closed ? sides.at(-1) : null))?.stops.at(-1), start = side.stops[0];
    if (!end) return;
    end.x = start.x, end.y = start.y;
    side.corner = end.tx * start.tx + end.ty * start.ty < smooth;
    if (side.corner) return;
    const x = end.tx + start.tx, y = end.ty + start.ty, long = hypot(x, y);
    end.tx = start.tx = x / long, end.ty = start.ty = y / long;
  });
  return { closed, length, sides };
}

export function parts({ closed, sides }: Track) {
  const first = closed ? max(0, sides.findIndex(side => side.corner)) : 0, found: Part[] = [];
  sides.forEach((_, i) => {
    const side = sides[(first + i) % sides.length];
    if (side.corner || !i) found.push({ knot: side.knot, length: 0, stops: [side.stops[0]] });
    const part = found[found.length - 1];
    for (const stop of side.stops.slice(1)) part.stops.push({ ...stop, at: part.length + stop.at });
    part.length += side.ruler.length;
  });
  return found;
}
