import { gp, type Drawing, type Vector2, type Vector3 } from "@gemma/core";
import { canvas, moved } from "@gemma/ui";
import { filled, loose, typeOf } from "@gemma/core/internal.ts";
import { ruler, type Path } from "@gemma/graphics/knots.ts";
import { paintSolid, rimsOf, sight, thinned, type Body, type Sight } from "./solid-view.ts";
import { stepsOf } from "./surface.ts";
import { capId, carry, kept, rails, rolled, sections, tracks, wallId, type Rolled, type Tube } from "./solids.ts";
import type { Section } from "./section.ts";
import type { Track } from "./trace.ts";

interface Setup { readonly join: string; readonly curveSteps: number | null; readonly view: Vector2 }
interface Swept { readonly path: Path; readonly profile: Path; readonly rotation: number; readonly start: number; readonly end: number }
const { PI, abs, cos, hypot, max, min, sin } = Math;
const finest = 8, mostCells = 3000, closest = 3;
const shown = ({ curveSteps }: Pick<Setup, "curveSteps">) => min(stepsOf(curveSteps) ?? finest, finest);

export const guides = kept((path: Path) => path.contours.map(ruler).find(way => way.length > 0));

const profiles = (profile: Path, config: Pick<Setup, "curveSteps">) => sections(profile, shown(config), true);
const reachOf = ({ x, y }: Pick<Section, "x" | "y">) => x.reduce((most, x, i) => max(most, hypot(x, y[i])), 0);

export function lookAt(config: Setup, path: Path, profile: Path | null) {
  const out = profile ? reachOf(profiles(profile, config)) : 0, x: number[] = [], y: number[] = [];
  for (const { rings } of rails(path, shown(config), config.join)) for (const ring of rings)
    for (const [way, far] of [[ring.left, out], [ring.right, -out]] as const) x.push(ring.x + far * way[0]), y.push(ring.y + far * way[1]);
  const [[left, right], [bottom, top]] = [x, y].map(list => [list.reduce((a, b) => min(a, b)), list.reduce((a, b) => max(a, b))]);
  return { ...sight(config.view, [(left + right) / 2, (bottom + top) / 2, 0], hypot(right - left, top - bottom, 2 * out) / 2), out };
}

function calm({ sides, length }: Track) {
  let best: { readonly long: number; readonly share?: number } = { long: 0 };
  for (const { start, stops } of sides) for (let i = 1; i < stops.length; i++) {
    const from = stops[i - 1].at, to = stops[i].at, share = (start + (from + to) / 2) / length, long = (to - from) * (1 - 0.1 * abs(share - 0.5));
    if (long > best.long) best = { long, share };
  }
  return best.share;
}

function tube(section: Section, turned: Rolled, rail: Tube, track: Track, { at, toward }: Sight): Body {
  const { rings, bands, closed, tube, length } = rail, { turn, beside, above } = turned, { place } = carry(turned, rail), last = rings.length - 1;
  const edges = [min, max].map(pick => beside.reduce((best, n, i) => pick(n, beside[best]) === n ? i : best, 0)), [low, high] = edges;
  const picked = [0], spots = rings.map((_, i) => edges.map(point => at(place(point, i))));
  for (let i = 1; i <= last; i++) {
    const before = spots[picked[picked.length - 1]], far = max(...spots[i].map(([x, y], side) => hypot(x - before[side][0], y - before[side][1])));
    if (i === last || far >= closest) picked.push(i);
  }
  const mean = ([a, b]: Vector2, [c, d]: Vector2, high: number): Vector3 => [(a + c) / 2, (b + d) / 2, high];
  return {
    section, length, closed, shares: picked.map(i => rings[i].v), mark: calm(track),
    place: (point, ring) => place(point, picked[ring]), flat: point => [beside[point], above[point]],
    bands: picked.slice(1).map((to, i) => {
      const from = picked[i], a = bands[from], b = bands[to - 1];
      const ways = { left: mean(a.left[0], b.left[1], a.left[2]), right: mean(a.right[0], b.right[1], a.right[2]) };
      return {
        plan: [[low, from], [low, to], [high, to], [high, from]].map(([point, ring]): Vector2 => {
          const [x, y] = place(point, ring);
          return [x, y];
        }),
        toward: [ways.left[0] * toward[0] + ways.left[1] * toward[1], toward[2]],
        normal({ point, nx, ny }) {
          const [side, up] = turn(nx, ny), way = beside[point] > 0 ? ways.left : ways.right;
          return [side * way[0], side * way[1], up * way[2]];
        },
      };
    }),
    outward(end) {
      const [x, y] = rings[end ? last : 0].left;
      return end ? [y, -x, 0] : [-y, x, 0];
    },
    onCap([x, y], end) {
      const [side, up] = turn(x, y), ring = rings[end ? last : 0], way = side > 0 ? ring.left : ring.right;
      return [ring.x + side * way[0], ring.y + side * way[1], up];
    },
    wallId: wall => wallId(section, wall, tube), capId: (cap, end) => capId(section, cap, end, tube),
  };
}

function tubes(steps: number, { join }: Pick<Setup, "join">, { path, profile, rotation, start, end }: Swept, look: Sight) {
  const section = sections(profile, steps, true), turned = rolled(section, rotation), lines = tracks(path, steps);
  const found = rails(path, steps, join, start, end).map(rail => tube(section, turned, rail, lines[rail.tube], look));
  const strips = section.walls.reduce((sum, { stops }) => sum + stops.length - 1, 0);
  return strips * found.reduce((sum, { bands }) => sum + bands.length, 0) <= mostCells ? found : null;
}

const flat = ({ at }: Sight, lines: readonly (readonly { readonly x: number; readonly y: number }[])[]) => thinned(lines.map(points => points.map(({ x, y }) => at([x, y, 0])))).map(line => gp.trail(line)).join("");

export function paintSweep(draw: Drawing, look: Sight & { readonly out: number }, config: Setup, values: { readonly [K in keyof Swept]: Swept[K] | null } & { readonly path: Path }) {
  const { path } = values;
  const whole = tracks(path, 16).filter(({ length }) => length).map(({ sides }) => sides.flatMap(({ stops }) => stops));
  draw.path(flat(look, whole), { stroke: "#9fb1b199", strokeWidth: 1.2, round: true });
  if (!filled(values)) return;
  const fewest = tubes(1, config, values, look);
  for (let steps = shown(config); fewest && steps; steps >>= 1) {
    const found = steps > 1 ? tubes(steps, config, values, look) : fewest;
    if (found && paintSolid(draw, look, found)) return;
  }
  draw.path(flat(look, rails(path, 1, config.join, values.start, values.end).map(({ rings }) => rings)), { stroke: "#4f9f8a", strokeWidth: max(1.5, 2 * look.out * look.scale), round: true });
}

const die = 77, middle = die / 2, seat = 30, hole = 23;
export function dieFace(config: Pick<Setup, "curveSteps">, profile: Path | null, rotation: number | null) {
  const { x, y, caps, walls } = profile ? profiles(profile, config) : { x: [], y: [], caps: [], walls: [] };
  const wired = typeOf("rotation") !== undefined, free = loose("rotation"), edge = wired ? "cable" : "#fff6dc90";
  let near = rotation ?? 0;
  return canvas(die, die, p => {
    const on = (far: number, degrees: number): Vector2 => [middle + far * cos(degrees * PI / 180), middle - far * sin(degrees * PI / 180)];
    p.circle(middle, middle, middle - 1, "steel");
    p.path(Array.from({ length: 24 }, (_, i) => gp.trail([on(seat + 1, 15 * i), on(i % 6 ? 33 : 36, 15 * i)])).join(""), { stroke: "#4d585c" });
    if (free < 1) {
      p.circle(middle, middle, seat, "glass");
      p.circle(middle, middle, seat - 2, { stroke: "cable", width: 1.3 });
    }
    p.circle(middle, middle, seat, { fill: "brass", opacity: free, onDrag: wired ? { rotation } : ({ from, dx, dy }) => {
      if (rotation === null || !dx && !dy) return { rotation };
      const x = from.x - middle, y = middle - from.y, a = x + dx, b = y - dy;
      if (hypot(a, b) < 3) return;
      const angle = rotation + Math.atan2(b * x - a * y, a * x + b * y) * 180 / PI;
      near = angle + 360 * Math.round((near - angle) / 360);
      return { rotation: moved(rotation, near - rotation, 1, { stops: 45 }) };
    }, cursor: "grab" });
    if (rotation === null) return;
    const scale = hole / (reachOf({ x, y }) || 1), [c, s] = [cos, sin].map(f => f(rotation * PI / 180) * scale);
    const at = (point: number): Vector2 => [middle + c * x[point] - s * y[point], middle - s * x[point] - c * y[point]];
    const cut = thinned(caps.flatMap(rimsOf).map(loop => loop.map(at))).map(loop => gp.trail(loop, true)).join("");
    if (cut) p.path(cut, { fill: "#0e1416", stroke: edge, width: 0.8 });
    const slits = thinned(walls.filter(wall => wall.open).map(({ stops }) => stops.map(stop => at(stop.point)))).map(line => gp.trail(line)).join("");
    if (slits) p.path(slits, { stroke: edge, width: 4 }), p.path(slits, { stroke: "#0e1416", width: 2.6 });
    if (cut || slits) p.circle(middle, middle, 1.5, wired ? "cable" : "#8fd0c0");
    p.path([on(seat - 5, rotation), on(seat - 2, rotation)], { stroke: wired ? "cable" : "#d8402c", width: 2.4 });
  });
}
