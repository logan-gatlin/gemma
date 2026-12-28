import { array, number, struct, transforms, vector, type Mesh, type Numbers, type Transform, type ValueOf, type Vector2, type Vector4 } from "@gemma/core";
import { clamp, memo, vectors } from "@gemma/core/internal.ts";
import { bounds, dash, drawing, layersOf, outline } from "@gemma/graphics";
import { chain, mapped, repaint, still, type Drawing, type Paint } from "@gemma/graphics/drawing.ts";
import { area, beside, crop, cut, flipped, line, off, type Line } from "./clipping.ts";
import { surfacePoints } from "./surface.ts";
import type { Contour, Matrix, Path } from "@gemma/graphics/knots.ts";
import type { Built } from "@gemma/graphics/pass.ts";

export interface Faces extends ReadonlyArray<Built["faces"][number]> {}
export interface Spot { readonly cell: number; readonly point: Vector2; readonly turn: Vector4; readonly lost?: boolean }
export type Seat = NonNullable<ReturnType<typeof locate>>;
export type Turned = Pick<Spot, "turn">;
export interface Asked { readonly face: number | null; readonly u: number | null; readonly v: number | null }
interface Joint { readonly face: number; readonly edge: number; readonly map: Matrix }
interface Link { readonly cell: number; readonly side: number; readonly map: Matrix; readonly inside?: boolean }
interface Cell { readonly face: number; readonly points: readonly Vector2[]; readonly lines: readonly (Line | null)[]; readonly links: readonly (Link | null)[]; readonly area: number }
type Plan = ReturnType<typeof plan>;
type Shape = readonly Vector2[];
interface Patch { readonly cell: number; readonly map: Matrix; readonly eye: Vector2; readonly rays: readonly Line[]; readonly away: number; readonly home?: boolean; readonly entry?: number }
export type Pieces = ValueOf<typeof Pieces>;
export interface Cut { readonly face: number; readonly order: number; readonly fill: Paint; readonly contours: readonly Contour[]; readonly map: Matrix }
interface Gathered { readonly order: number; readonly whole: Matrix; readonly layer: { readonly path: { readonly contours: Contour[] }; readonly fill: Paint } }
const { abs, floor, hypot, log2, max, min } = Math, { cross, minus, mix, plus, times, unit } = vectors;

export const Pieces = array(struct({ face: number(), size: vector(2), drawing: drawing() }, "drawing piece"));

export const along = ([a, b, c, d]: Numbers, [x, y]: Numbers): Vector2 => [a * x + c * y, b * x + d * y];
export const at = (map: Matrix, point: Vector2) => plus(along(map, point), [map[4], map[5]]);
export const level: Vector4 = [1, 0, 0, 1];
export const inverse = ([a, b, c, d, e, f]: Matrix): Matrix => {
  const area = a * d - b * c, turn: Vector4 = [d / area, -b / area, -c / area, a / area];
  return [...turn, ...along(turn, [-e, -f])];
};

export const distance = (a: Numbers, b: Numbers) => hypot(b[0] - a[0], b[1] - a[1]);

function glue(a: Shape, k: number, b: Shape, e: number): Matrix | null {
  const from = a[k], to = a[(k + 1) % a.length], start = b[(e + 1) % b.length], end = b[e];
  if (!start || !end) return null;
  const one = distance(from, to), two = distance(start, end);
  if (!(one > 0 && two > 0)) return null;
  const [ux, uy] = times(minus(to, from), 1 / one), [vx, vy] = times(minus(end, start), 1 / two), grow = two / one;
  const turn: Vector4 = [grow * vx * ux + vy * uy, grow * vy * ux - vx * uy, grow * vx * uy - vy * ux, grow * vy * uy + vx * ux];
  const [x, y] = along(turn, from);
  return [...turn, start[0] - x, start[1] - y];
}

function parts(points: Shape, slack: number) {
  const turn = (a: number, b: number, c: number) => {
    const [[x, y], [x1, y1], [x2, y2]] = [points[a], points[b], points[c]];
    return (x1 - x) * (y2 - y) - (y1 - y) * (x2 - x);
  };
  const left = points.map((_, i) => i), triangles: number[][] = [], flat = slack ** 2;
  const around = (i: number) => [left[(i || left.length) - 1], left[i], left[(i + 1) % left.length]] as const;
  if (left.every((_, i) => turn(...around(i)) >= -flat)) return [left];
  const dents = new Set(left.filter((_, i) => turn(...around(i)) <= flat));
  const same = (p: number, q: number) => points[p][0] === points[q][0] && points[p][1] === points[q][1];
  while (left.length > 3) {
    const free = (b: number, i: number) => {
      if (dents.has(b)) return false;
      const [a, , c] = around(i);
      for (const p of dents)
        if (turn(a, b, p) >= 0 && turn(b, c, p) >= 0 && turn(c, a, p) >= 0 && !same(p, a) && !same(p, b) && !same(p, c)) return false;
      return true;
    };
    const ear = max(0, left.findIndex(free));
    triangles.push([...around(ear)]);
    left.splice(ear, 1);
    for (const i of [ear % left.length, (ear + left.length - 1) % left.length])
      if (turn(...around(i)) > flat) dents.delete(left[i]);
      else dents.add(left[i]);
  }
  return [...triangles, left];
}

export const plan = memo((faces: Faces) => {
  const largest = faces.reduce((most, { size }) => max(most, ...size), 0) || 1, least = 1e-6 * largest, slack = 1e-9 * largest;
  const sheets = faces.map(({ id, name, size, corners }) => {
    const [w, h] = size.map(n => max(n, least));
    return { id, name, size: [w, h] as Vector2, empty: min(...size) < least, points: corners.map(([u, v]): Vector2 => [u * w, v * h]) };
  });
  const index = new Map(sheets.map(({ id }, i) => [id, i]));
  const joints = faces.map(({ neighbors }, i) => neighbors.map((next, edge): Joint | null => {
    const face = next ? index.get(next.face) : undefined;
    if (!next || face === undefined) return null;
    const map = glue(sheets[i].points, edge, sheets[face].points, next.edge);
    return map ? { face, edge: next.edge, map } : null;
  }));
  const cells = sheets.flatMap(({ points }, face) => parts(points, slack).map(corners => ({ face, corners })));
  const sides = new Map(cells.flatMap(({ face, corners }, cell) => corners.map((from, side) =>
    [[face, from, corners[(side + 1) % corners.length]].join(), { cell, side }] as const)));
  return {
    sheets, joints, index, largest, slack,
    own: sheets.map((_, face) => cells.flatMap((cell, i) => cell.face === face ? [i] : [])),
    cells: cells.map(({ face, corners }): Cell => {
      const points = corners.map(i => sheets[face].points[i]), count = sheets[face].points.length;
      const lines = points.map((a, i) => line(a, points[(i + 1) % points.length]));
      const links = corners.map((from, i): Link | null => {
        const to = corners[(i + 1) % corners.length], within = to !== (from + 1) % count, joint = within ? null : joints[face][from];
        const beyond = within ? sides.get([face, to, from].join()) : joint && sides.get([joint.face, joint.edge, (joint.edge + 1) % sheets[joint.face].points.length].join());
        return beyond ? { ...beyond, map: joint ? joint.map : still, inside: within } : null;
      });
      return { face, points, lines, links, area: area(points) };
    }),
  };
});

const mostSteps = 1000;
function walk({ cells, slack }: Plan, { cell, point, turn, lost }: Spot, step: Vector2): Spot {
  let way = along(turn, step);
  if (lost) return { cell, point: plus(point, way), turn, lost };
  const passed = new Map<string, { readonly point: Vector2; readonly left: number; readonly course: Vector2 }>();
  for (let count = 0; count < mostSteps; count++) {
    const { lines, links } = cells[cell], length = hypot(...way);
    if (!length) break;
    let exit = -1, part = 1 - 1e-12, steep = 0;
    lines.forEach((line, i) => {
      const out = line ? -(line[0] * way[0] + line[1] * way[1]) : 0;
      if (out <= 1e-9 * length) return;
      const reached = max(0, line ? off(line, point) : 0) / out, same = abs(reached - part) < 1e-12 && exit >= 0;
      if (same ? out > steep : reached < part) exit = i, part = reached, steep = out;
    });
    if (exit < 0) return { cell, point: plus(point, way), turn };
    const gone = times(way, part), link = links[exit];
    point = plus(point, gone);
    way = minus(way, gone);
    if (!link) return { cell, point: plus(point, way), turn, lost: true };
    const key = cell + " " + exit, before = passed.get(key), left = hypot(...way), course = times(way, 1 / left);
    if (before && left && before.left > left && distance(before.point, point) < slack && distance(before.course, course) < 1e-9) {
      way = times(way, left % (before.left - left) / left);
      passed.clear();
    } else passed.set(key, { point, left, course });
    ({ cell } = link);
    point = at(link.map, point), way = along(link.map, way);
    turn = [...along(link.map, turn), ...along(link.map, [turn[2], turn[3]])];
  }
  return { cell, point, turn };
}

export function nearest({ points, lines, links }: Pick<Cell, "points" | "lines" | "links">, goal: Vector2, slack: number = 0) {
  if (lines.every(line => !line || off(line, goal) >= -slack)) return { point: goal, away: 0 };
  let best = { point: goal, away: Infinity };
  points.forEach((a, i) => {
    if (links[i]?.inside) return;
    const b = points[(i + 1) % points.length], length = distance(a, b);
    const t = length ? ((goal[0] - a[0]) * (b[0] - a[0]) + (goal[1] - a[1]) * (b[1] - a[1])) / length ** 2 : 0;
    const point = mix(a, b, clamp(t)), away = distance(point, goal);
    if (away < best.away - slack) best = { point, away };
  });
  return best;
}

export function locate(faces: Faces, { face, u, v }: Asked) {
  if (face === null || u === null || v === null) return null;
  const surface = plan(faces), { cells, sheets, slack } = surface, home = surface.index.get(floor(face));
  if (home === undefined || !sheets[home].points.length) return null;
  const goal: Vector2 = [u * sheets[home].size[0], v * sheets[home].size[1]];
  let spot: Spot | null = null, near = Infinity;
  for (const cell of surface.own[home]) {
    const { point, away } = nearest(cells[cell], goal, slack);
    if (away < near - slack) near = away, spot = { cell, point, turn: level };
  }
  if (!spot) return null;
  if (near) {
    const [x, y] = minus(goal, spot.point);
    spot = walk(surface, walk(surface, spot, [x, 0]), [0, y]);
  }
  const sheet = sheets[cells[spot.cell].face], [s, t] = spot.point.map((n, i) => n / sheet.size[i]);
  const lost = !!spot.lost, held = (n: number) => lost ? n : clamp(n);
  return { ...spot, lost, face: sheet.id, u: held(s), v: held(t) };
}

export function axes({ turn }: Turned, angle: number): Vector4 {
  const { x, y } = transforms.from({ rotation: angle });
  return [...along(turn, x), ...along(turn, y)];
}

const finder = memo(surfacePoints);
export function pose(mesh: Mesh, spot: Seat, angle: number): Transform<3> | null {
  const found = spot.lost ? null : finder(mesh)(spot.face, spot.u, spot.v);
  if (!found) return null;
  const { position, normal } = found, [right, up] = axes(spot, angle);
  const tangent = found.tangent ?? unit(cross([0, 1, 0], normal)) ?? [1, 0, 0], bitangent = cross(normal, tangent);
  const x = unit(plus(times(tangent, right), bitangent, up)) ?? tangent;
  return { x, y: cross(normal, x), z: normal, origin: position };
}

const inked = (path: Path, fill: Paint | undefined) => {
  const box = fill && bounds(path);
  if (!box) return [];
  const [left, bottom, right, top] = box, corners: Shape = [[left, bottom], [right, bottom], [right, top], [left, top]];
  return [{ path, fill, box: corners }];
};
const fills = memo((drawing: Drawing) => {
  const known = new Map<number, ReturnType<typeof inked>>();
  return (fine: number) => {
    let made = known.get(fine);
    if (!made) known.set(fine, made = layersOf(drawing).flatMap(({ path, fill, stroke }) => [
      ...inked({ contours: path.contours.filter(contour => contour.closed) }, fill),
      ...stroke && stroke.width > 0 ? inked(outline(dash(path, stroke.dash, stroke.offset), stroke, fine), stroke.paint) : [],
    ]));
    return made;
  };
});

const mostPatches = 1000;
function patches({ cells, own, largest, slack }: Plan, spot: Spot, reach: number) {
  const { face, points, lines } = cells[spot.cell];
  const solid = (shapes: readonly Shape[], cell: number) => shapes.map(shape => shape.filter((p, i) => distance(p, shape[(i || shape.length) - 1]) > slack))
    .filter(shape => shape.length > 2 && area(shape) > 1e-8 * cells[cell].area);
  const mean = (axis: number) => points.reduce((sum, p) => sum + p[axis] / points.length, 0), middle: Vector2 = [mean(0), mean(1)];
  const trace = 1e-6 * largest, onEdge = !spot.lost && lines.some(line => line && off(line, spot.point) < trace);
  const eye = onEdge ? mix(spot.point, middle, min(1, trace / distance(spot.point, middle))) : spot.point;

  const share = (shape: Shape, patch: Patch, other: Patch) => {
    const [a, b] = [patch.eye, other.eye], length = distance(a, b);
    if (length < 1e-3 * trace) return [shape];
    const [x, y] = [(a[0] - b[0]) / length, (a[1] - b[1]) / length];
    const nearer: Line = [x, y, -(x * (a[0] + b[0]) + y * (a[1] + b[1])) / 2], result = [crop(shape, beside([nearer]))];
    let rest = crop(shape, beside([flipped(nearer)]));
    for (const ray of other.rays) {
      result.push(crop(rest, beside([flipped(ray)])));
      rest = crop(rest, beside([ray]));
    }
    return solid(result, patch.cell);
  };

  const found: (Patch & { readonly shapes: readonly Shape[] })[] = [], waiting = own[face].map((cell): Patch => ({ cell, map: still, eye, rays: [], away: 0, home: true }));
  while (waiting.length && found.length < mostPatches) {
    const next = waiting.reduce((best, { away }, i) => away < waiting[best].away ? i : best, 0);
    const [patch] = waiting.splice(next, 1), { points, lines, links } = cells[patch.cell];
    let shapes: Shape[] = solid([crop(points, beside(patch.rays))], patch.cell);
    for (const other of found) if (other.cell === patch.cell) shapes = shapes.flatMap(shape => share(shape, patch, other));
    if (!shapes.length) continue;
    found.push({ ...patch, shapes });
    links.forEach((link, i) => {
      const edge = lines[i];
      if (!edge || !link || i === patch.entry || patch.home && link.inside || !(off(edge, patch.eye) > 0)) return;
      const from = points[i], to = points[(i + 1) % points.length], length = distance(from, to);
      const seen = shapes.flat().filter(p => abs(off(edge, p)) <= slack).map(p => distance(from, p) / length);
      const [low, high] = [min(...seen), max(...seen)];
      if (!(high - low > 1e-9)) return;
      const window = [mix(from, to, low), mix(from, to, high)] as const, [x, y] = minus(window[1], window[0]);
      const t = ((patch.eye[0] - window[0][0]) * x + (patch.eye[1] - window[0][1]) * y) / (x * x + y * y);
      const away = distance(patch.eye, mix(...window, clamp(t)));
      if (away >= reach) return;
      const [a, b, sight] = [...window, patch.eye].map(p => at(link.map, p));
      waiting.push({
        cell: link.cell, entry: link.side, map: chain(link.map, patch.map), eye: sight, away,
        rays: [line(sight, a), line(b, sight)].filter(ray => ray !== null),
      });
    });
  }
  return found.map((patch, i) => ({
    ...patch,
    shapes: found.slice(i + 1).filter(({ cell }) => cell === patch.cell)
      .reduce((shapes, other) => shapes.flatMap(shape => share(shape, patch, other)), patch.shapes),
  }));
}

export function spread(faces: Faces, drawings: readonly Drawing[], spot: Spot, { angle, scale }: { readonly angle: number; readonly scale: number }): Cut[] {
  if (!scale) return [];
  const surface = plan(faces), { cells, sheets, largest, slack } = surface;
  const map: Matrix = [...times(axes(spot, angle), scale), ...spot.point];
  const fine = 2 ** floor(log2(5e-4 * largest / abs(scale)));
  const layers = drawings.flatMap(drawing => fills(drawing)(fine));
  const reach = max(0, ...layers.flatMap(({ box }) => box.map(corner => distance(at(map, corner), spot.point))));
  if (!reach) return [];
  return patches(surface, spot, reach).flatMap(patch => {
    const { face } = cells[patch.cell], total = chain(patch.map, map);
    if (sheets[face].empty) return [];
    return layers.flatMap(({ path, fill, box }, order) => {
      const corners = box.map(corner => at(total, corner));
      const near = patch.shapes.filter(shape => shape.every((a, i) => {
        const side = line(a, shape[(i + 1) % shape.length]);
        return !side || corners.some(corner => off(side, corner) > 0);
      }));
      if (!near.length) return [];
      const whole = mapped(path, total), contours = near.flatMap(shape => cut(whole.contours, shape, slack));
      return contours.length ? [{ face, order, fill: repaint(fill, total), contours, map: total }] : [];
    });
  });
}

export function gather(cuts: readonly Cut[], places?: readonly Matrix[]) {
  const layers: Gathered[] = [];
  for (const { face, order, fill, contours, map } of cuts.toSorted((a, b) => a.order - b.order)) {
    const place = places?.[face], whole = place ? chain(place, map) : map, size = hypot(...whole.slice(0, 4));
    const own = place ? mapped({ contours }, place).contours : contours;
    const same = layers.findLast(other => other.order === order &&
      (Array.isArray(fill) || other.whole.every((n, i) => abs(n - whole[i]) <= 1e-6 * (i < 4 ? size : 1 + abs(n)))));
    if (same) same.layer.path.contours.push(...own);
    else layers.push({ order, whole, layer: { path: { contours: [...own] }, fill: place ? repaint(fill, place) : fill } });
  }
  return layers.map(({ layer }) => layer);
}

export const pieces = (faces: Faces, cuts: readonly Cut[]): Pieces => faces.flatMap(({ id, size }, face) => {
  const layers = gather(cuts.filter(piece => piece.face === face));
  return layers.length ? [{ face: id, size, drawing: { layers } }] : [];
});
