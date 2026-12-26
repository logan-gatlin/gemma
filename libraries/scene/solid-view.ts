import { gp, instruments, ui, type Mesh, type Numbers, type Tools, type Vector2, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { behind, counts, orbit, scaleBar, shade } from "./orbit.ts";
import { digits } from "./viewer.ts";
import type { Cap, Section, Spot, Wall } from "./section.ts";

type Points = readonly Vector2[];
type Line = readonly [Vector2, Vector2];
type Ends = readonly (readonly Line[])[];
type Drawn = NonNullable<Parameters<Tools["draw"]["path"]>[1]>;
type Normal = { normal(stop: Spot): Vector3 }["normal"];
interface Span { readonly points: Points; readonly low: number; readonly high: number; rank?: number }
interface Mark { readonly at: Vector2; readonly ring: number }
interface Seen { readonly id: number; readonly i: number; readonly loops: readonly Points[] }
export type Sight = ReturnType<typeof sight>;
export interface Body {
  readonly section: Section; readonly shares: readonly number[]; readonly length: number; readonly closed: boolean; readonly mark?: number;
  readonly bands: readonly { readonly plan: Points; readonly toward: Numbers; readonly normal: Normal }[];
  place(point: number, ring: number): Vector3; flat(point: number): Vector2; outward(end: boolean): Vector3; onCap(point: Vector2, end: boolean): Vector3; wallId(wall: Wall): number; capId(cap: Cap, end: boolean): number;
}
export interface Handle { readonly at: Vector2; readonly way?: Vector2 | null; readonly action?: string | false }
interface Glass { readonly preview: boolean; readonly mesh: Mesh | null; readonly scale?: number; readonly note: string | null }
const { abs, floor, hypot, max, min } = Math, { dot, mix, plus, unit } = vectors;
const width = 322, height = 228, center = [width / 2, 106], radius = 94;
const jacks = { path: 24, mesh: 109 };
const mostPaths = 4000, mostSides = 8000, mostCells = 400, mostPairs = 2e5;

const spanOf = ({ stops }: Wall): Vector2 => [stops[0].u, stops[stops.length - 1].u];
const short = ([p, q]: Line) => mix(p, q, min(1, 2 / (hypot(q[0] - p[0], q[1] - p[1]) || 1)));

export function sight(view: Vector2, middle: Vector3, reach: number) {
  const eye = orbit(view), { right, up } = eye, scale = radius / reach;
  const x0 = center[0] - scale * dot(middle, right), y0 = center[1] + scale * dot(middle, up);
  return { ...eye, scale, at: (v: Vector3): Vector2 => [x0 + scale * dot(v, right), y0 - scale * dot(v, up)] };
}

function layers(shapes: readonly Points[], [dx, dy]: Numbers, open = false) {
  const spans = shapes.map((shape): Span => {
    const points = shape.map(([x, y]): Vector2 => [x * dy - y * dx, x * dx + y * dy]), across = points.map(point => point[0]);
    return { points, low: across.reduce((a, b) => min(a, b)), high: across.reduce((a, b) => max(a, b)) };
  });
  const gap = 1e-6 * spans.reduce((most, { low, high }) => max(most, high - low), 0);
  function near({ points }: Span, at: number) {
    let sum = 0, sides = 0;
    for (let i = open ? 1 : 0; i < points.length; i++) {
      const [a, from] = points[(i || points.length) - 1], [b, to] = points[i];
      if (a <= at !== b <= at) sum += from + (to - from) * (at - a) / (b - a), sides++;
    }
    return sum / sides;
  }
  function rank(span: Span): number {
    if (span.rank !== undefined) return span.rank;
    span.rank = 0;
    for (const other of spans) {
      const low = max(span.low, other.low), high = min(span.high, other.high);
      if (other === span || high - low <= gap) continue;
      const at = (low + high) / 2;
      if (near(other, at) < near(span, at)) span.rank = max(span.rank, rank(other) + 1);
    }
    return span.rank;
  }
  const found: number[][] = [];
  spans.forEach((span, i) => (found[rank(span)] ??= []).push(i));
  return found.filter(layer => !!layer);
}

export function thinned(loops: readonly Points[]) {
  for (let gap = 0.2; ; gap *= 2) {
    const kept = loops.map(loop => {
      let last: Vector2 | null = null;
      return loop.filter(point => !(last && hypot(point[0] - last[0], point[1] - last[1]) < gap) && (last = point));
    });
    if (kept.reduce((sum, loop) => sum + loop.length + 1, 0) <= mostSides) return kept;
  }
}

function inside(loops: readonly Points[], [x, y]: Vector2) {
  let found = false;
  for (const loop of loops) loop.forEach(([ax, ay], i) => {
    const [bx, by] = loop[(i + 1) % loop.length];
    if (ay <= y !== by <= y && x < ax + (bx - ax) * (y - ay) / (by - ay)) found = !found;
  });
  return found;
}

function within<T>(list: readonly T[], value: number, of: (item: T) => number) {
  let low = 0, high = list.length - 1;
  if (!(value >= of(list[low]) && value <= of(list[high]))) return null;
  while (high - low > 1) {
    const k = (low + high) >> 1;
    if (of(list[k]) <= value) low = k;
    else high = k;
  }
  const from = of(list[low]), to = of(list[high]);
  return { k: high, t: to > from ? (value - from) / (to - from) : 0 };
}

export function rimsOf({ corners }: Cap) {
  const seen = new Set<Wall>(), loops: number[][] = [];
  for (const { wall: first } of corners) {
    if (!first || seen.has(first)) continue;
    const loop: number[] = [];
    for (let wall: Wall | undefined = first; wall && !seen.has(wall); wall = wall.after) seen.add(wall), loop.push(...wall.stops.slice(1).map(stop => stop.point));
    loops.push(loop);
  }
  return loops;
}

export const paintSolid = (p: Tools, look: Sight, bodies: readonly Body[]) => [true, false].some(sorted => {
  const paths = picture(look, bodies, sorted);
  if (paths.length > mostPaths) return false;
  for (const [d, options] of paths) p.draw.path(d, options);
  return true;
});
function picture(eye: Sight, bodies: readonly Body[], sorted: boolean) {
  const { ivory, mint } = instruments, { at, look, scale, toward } = eye, seen: Seen[] = [], paths: [string, Drawn][] = [];
  const fill = (d: string, options: Drawn) => paths.push([d, options]), path = (d: string, stroke: string, strokeWidth: number) => fill(d, { stroke, strokeWidth, round: true });
  const order = (shapes: readonly Points[], times: number, way: Numbers, open?: boolean) => sorted && shapes.length > 1 && shapes.length ** 2 * times <= mostPairs ? layers(shapes, way, open) : [shapes.map((_, i) => i)];
  const lines = (pieces: readonly string[], color: string, weight: number) => {
    for (let i = 0; i < pieces.length; i += mostSides / 2) path(pieces.slice(i, i + mostSides / 2).join(""), color, weight);
  };

  const solids = bodies.map(body => {
    const { section, shares, place } = body, spots = shares.map((): Vector2[] => []), spot = (point: number, ring: number) => spots[ring][point] ??= at(place(point, ring));
    const strips = section.walls.flatMap(wall => wall.stops.slice(1).map((b, i) => ({ wall, a: wall.stops[i], b, i })));
    const facing = body.bands.map((_, i) => strips.map(({ a, b }) => {
      const from = spot(a.point, i), to = spot(b.point, i), far = spot(b.point, i + 1), near = spot(a.point, i + 1);
      const area = (far[0] - from[0]) * (near[1] - to[1]) - (far[1] - from[1]) * (near[0] - to[0]);
      return area < -1e-6 ? 1 : area > 1e-6 ? -1 : 0;
    }));
    const narrow = new Set(section.walls.filter(wall => spanOf(wall).reduce((from, to) => to - from) * wall.length * scale < 3));
    return { ...body, strips, spot, facing, narrow, rims: section.caps.map(rimsOf), ends: [] as Ends[] };
  });

  function paintBand({ body, i, toward, normal }: typeof bands[number]) {
    const { flat, strips, spot, facing, closed, narrow, wallId } = body, last = facing.length - 1, sides = facing[i], runs: number[][] = [];
    const shown = (k: number) => sides[k] > 0 || sides[k] < 0 && strips[k].wall.open;
    strips.forEach(({ a }, k) => {
      if (!shown(k)) return;
      if (k && shown(k - 1) && sides[k - 1] === sides[k] && strips[k - 1].b.point === a.point) runs[runs.length - 1].push(k);
      else runs.push([k]);
    });
    const ahead = (k: number, step: number) => {
      for (let j = i + step; j >= 0 && j <= last; j += step) if (facing[j][k]) return facing[j][k];
    };
    const plain = runs.reduce((sum, run) => sum + run.length, 0) > mostCells, painted: { readonly ends: Ends; readonly quads: readonly Points[] }[] = [];
    for (const layer of order(runs.map(run => [flat(strips[run[0]].a.point), ...run.map(k => flat(strips[k].b.point))]), bands.length, toward, true)) {
      const fills = new Map<string, string[]>(), faint: string[] = [], strong: string[] = [], ends: [Line[], Line[]] = [[], []], quads: Points[] = [];
      for (const k of layer.flatMap(index => runs[index])) {
        const { wall, a, b, i: step } = strips[k], from = spot(a.point, i), to = spot(b.point, i), far = spot(b.point, i + 1), near = spot(a.point, i + 1);
        const n = normal(a), m = normal(b), side = sides[k], color = side > 0 ? shade(look(plus(n, m))) : behind, quad = [from, to, far, near];
        const own = fills.get(color), piece = gp.trail(quad, true);
        if (own) own.push(piece);
        else fills.set(color, [piece]);
        quads.push(quad), seen.push({ id: wallId(wall), i, loops: [quad] });
        if (plain) continue;
        const line = (a: Vector2, b: Vector2, border: boolean) => {
          if (border) strong.push(gp.trail([a, b]));
          else if (min(hypot(to[0] - from[0], to[1] - from[1]), hypot(near[0] - from[0], near[1] - from[1])) > 3) faint.push(gp.trail([a, b]));
        };
        const starts = !step || sides[k - 1] !== side, stops = step === wall.stops.length - 2 || sides[k + 1] !== side;
        if (!narrow.has(wall)) {
          line(from, near, starts);
          if (stops) line(to, far, true);
          if (starts) ends[0].push([from, near]), ends[1].push([near, from]);
          if (stops) ends[0].push([to, far]), ends[1].push([far, to]);
        }
        line(from, to, !i || ahead(k, -1) === -side);
        if (i === last || ahead(k, 1) === -side) line(near, far, true);
      }
      for (const [color, pieces] of fills) for (let i = 0; i < pieces.length; i += mostSides / 5)
        fill(pieces.slice(i, i + mostSides / 5).join(""), { fill: color, stroke: color, strokeWidth: 0.6 });
      lines(faint, mint + "48", 0.7);
      lines(strong, mint, 1.6);
      const joints: string[] = [];
      for (const end of [0, 1]) for (const own of ends[end]) {
        const others = body.ends.at((end ? i + 1 : i - 1) % facing.length)?.[1 - end], far = ([[x, y]]: Line) => hypot(x - own[0][0], y - own[0][1]);
        const next = others?.reduce((best, line) => far(line) < far(best) ? line : best, others[0]);
        if (next && far(next) < 2) joints.push(gp.trail([short(own), own[0], next[0], short(next)]));
      }
      lines(joints, mint, 1.6);
      painted.push({ ends, quads });
    }
    body.ends[i] = [0, 1].map(end => painted.flatMap(({ ends }, layer) => ends[end].filter(line =>
      !painted.slice(layer + 1).some(({ quads }) => inside(quads, short(line))))));
    if (closed) return;
    if (!i) paintCap(body, false, 0);
    if (i === last) paintCap(body, true, last + 1);
  }
  function paintCap(body: (typeof solids)[number], end: boolean, ring: number) {
    const normal = body.outward(end);
    if (!body.section.caps.length || dot(normal, toward) < 1e-6) return;
    const caps = body.rims.map(loops => loops.map(loop => loop.map(point => body.spot(point, ring))));
    const d = thinned(caps.flat()).map(loop => gp.trail(loop, true)).join("");
    fill(d, { fill: shade(look(normal)), nonzero: true });
    path(d, mint, 1.6);
    caps.forEach((loops, i) => seen.push({ id: body.capId(body.section.caps[i], end), i: ring, loops }));
  }

  const bands = solids.flatMap(body => body.bands.map((band, i) => ({ ...band, body, i })));
  for (const layer of order(bands.map(band => band.plan), 1, toward)) for (const k of layer) paintBand(bands[k]);

  function stamp(id: number, [long, high]: Vector2, room: number, v0: number, center: (half: number) => number, on: (u: number, v: number) => Mark | null) {
    const glyphs = [...String(id)], pitch = 0.76, wide = 0.6 + pitch * (glyphs.length - 1), w = wide / 2;
    const tall = 0.42 * min(high, room * 0.6 / wide);
    if (tall * scale < 9) return;
    const u0 = center(w * tall / long), place = ([x, y]: Vector2) => on(u0 + x * tall / long, v0 + y * tall / high);
    const corners: Points = [[-w, 0], [w, 0], [0, -0.5], [0, 0.5], [-w, -0.5], [w, -0.5], [w, 0.5], [-w, 0.5]], frame = corners.map(place).filter(spot => spot !== null);
    const clear = ({ at, ring }: Mark) => {
      const top = seen.findLast(({ loops }) => inside(loops, at));
      return top?.id === id && abs(top.i - ring) <= 1;
    };
    if (frame.length < corners.length || !frame.every(clear)) return;
    const [left, right, bottom, up] = frame.map(spot => spot.at), small = min(hypot(right[0] - left[0], right[1] - left[1]) / wide, hypot(up[0] - bottom[0], up[1] - bottom[1]));
    if (small < 9) return;
    const dash: readonly Points[] = [[[-0.2, 0], [0.2, 0]]], strokes = glyphs.flatMap((glyph, i) => (glyph === "-" ? dash : digits[Number(glyph)])
      .map(stroke => stroke.map(([x, y]) => place([x + (i - (glyphs.length - 1) / 2) * pitch, y])).filter(spot => spot !== null)));
    path(strokes.map(stroke => gp.trail(stroke.map(({ at }) => at))).join(""), ivory, min(2.2, 0.6 + small * 0.05));
  }
  const middle = ({ stops }: Wall, normal: Normal) => (half: number) => {
    const normals = stops.map((stop): Vector3 => unit(normal(stop)) ?? [0, 0, 0]);
    const facing = (u: number) => {
      const { k, t } = within(stops, u - floor(u), stop => stop.u) ?? { k: 1, t: 0 };
      return mix(normals[k - 1], normals[k], t);
    };
    let best = { score: -Infinity, u: 0 };
    for (let k = 1; k < stops.length; k++) for (const u of [(stops[k - 1].u + stops[k].u) / 2, stops[k].u]) {
      const [before, at, after] = [u - half, u, u + half].map(facing);
      const score = min(dot(before, toward), dot(at, toward), dot(after, toward)) * (1 + dot(before, after));
      if (score > best.score) best = { score, u };
    }
    return best.u;
  };
  for (const body of solids) {
    const { section, shares, length, strips, facing, spot, mark = 0.5 } = body, home = shares.findIndex((share, i) => i && share >= mark);
    let first = 0;
    for (const wall of section.walls) {
      const id = body.wallId(wall), own = first, [from, to] = spanOf(wall), loop = wall.after === wall && to - from === 1;
      first += wall.stops.length - 1;
      if (home < 1 || mark < shares[0]) continue;
      const room = wall.length * (loop ? 0.7 : to - from), center = loop ? middle(wall, body.bands[home - 1].normal) : () => (from + to) / 2;
      stamp(id, [wall.length, length], room, mark, center, (u, v) => {
        const across = within(wall.stops, loop ? u - floor(u) : u, stop => stop.u), along = within(shares, v, share => share);
        if (!across || !along || facing[along.k - 1][own + across.k - 1] !== 1) return null;
        const { a, b } = strips[own + across.k - 1], [low, high] = [along.k - 1, along.k].map(ring => mix(spot(a.point, ring), spot(b.point, ring), across.t));
        return { at: mix(low, high, along.t), ring: along.k - 1 };
      });
    }
    if (body.closed || !section.box) continue;
    const [left, bottom, w, h] = section.box;
    for (const cap of section.caps) for (const end of [false, true])
      stamp(body.capId(cap, end), [w, h], w, 0.5, () => 0.5, (u, v) => ({ at: at(body.onCap([left + (end ? u : 1 - u) * w, bottom + v * h], end)), ring: end ? shares.length - 1 : 0 }));
  }
  return paths;
}

export function solidGlass({ preview, mesh, scale, note }: Glass, paint: (p: Tools) => void, handles: readonly Handle[] = [], measure?: (p: Tools) => void) {
  const { amber, tint } = instruments, fault = instruments.faultOf();
  const panel = instruments.face(width, height, p => {
    const { draw } = p;
    p.well(0, 0, width, height);
    if (fault) return instruments.complain(p, fault);
    paint(p);
    if (preview && !note) p.veil();
    if (mesh) counts(p, mesh);
    if (scale) scaleBar(p, scale);
    measure?.(p);
    p.note(note);
    handles.forEach(({ at: [x, y], way, action }, i) => {
      if (handles.slice(i + 1).some(({ at }) => hypot(at[0] - x, at[1] - y) < 4)) return;
      if (!way) return p.bead(x, y, 5.8, !action, amber);
      const head = gp.trail([[8, 0], [-4.5, 6], [-2, 0], [-4.5, -6]]
        .map(([far, side]): Vector2 => [x + far * way[0] - side * way[1], y + far * way[1] + side * way[0]]), true);
      if (!action) return p.driven(head);
      draw.path(head, { fill: "#12191b", stroke: "#12191b", strokeWidth: 2.6, round: true });
      draw.path(head, { fill: tint(amber, 0.15) });
    });
  });
  const glass = gp.div().sizeFull().relative()
    .child(gp.div().absolute().inset(0).child(panel).onDrag(ui.action("look"), { follows: true }))
    .children(fault ? [] : handles.map(({ at, action }) => instruments.grip(at, action, undefined, 18)));
  return instruments.mount(ui.fixed(width, height, glass), { path: jacks.path }, { mesh: jacks.mesh });
}
