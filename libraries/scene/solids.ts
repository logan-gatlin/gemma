import { transforms, type Vector2, type Vector3 } from "@gemma/core";
import { memo, vectors } from "@gemma/core/internal.ts";
import { createSurface, Surface } from "./surface.ts";
import { column, rail, type Band, type Rail } from "./rail.ts";
import { section, type Cap, type Section, type Spot, type Wall } from "./section.ts";
import { extent, largest, trace } from "./trace.ts";
import type { Path } from "@gemma/graphics/knots.ts";
import { inset, profile, radiusOf } from "./bevel.ts";
import { lateMesh, type Built } from "@gemma/graphics/pass.ts";

type Patch = Built["faces"][number];
type Writer = ReturnType<typeof writer>;
interface Way { readonly length: number; readonly from: number; readonly to: number; readonly closed?: boolean }
type Rim = { readonly cap: Cap; readonly edges: number[] };
export type Rolled = ReturnType<typeof rolled>;
interface Stop extends ReturnType<typeof column> { readonly z: number; readonly u: number; readonly across: number; readonly up: number; readonly side: "left" | "right" }
const { hypot } = Math;
const lastFace = 2 ** 24;
const mostVertices = 1.5e6;

export function kept<K extends object, S extends readonly unknown[], T>(build: (key: K, ...settings: S) => T, limit = 8) {
  const known = new WeakMap<K, Map<string, T>>(), numbers = new WeakMap<object, number>();
  let count = 0;
  const name = (value: unknown) => {
    if (typeof value !== "object" || !value) return value;
    if (!numbers.has(value)) numbers.set(value, count++);
    return "#" + numbers.get(value);
  };
  return (path: K, ...settings: S) => {
    const recent = known.get(path) ?? new Map<string, T>(), key = settings.map(name).join();
    const result = recent.get(key) ?? build(path, ...settings);
    recent.delete(key);
    recent.set(key, result);
    const [oldest] = recent.keys();
    if (recent.size > limit) recent.delete(oldest);
    known.set(path, recent);
    return result;
  };
}

export const sections = kept((path: Path, divisions: number, open: boolean = false) => section(path, 4 * divisions, { open }));
export const tracks = kept((path: Path, divisions: number) => {
  const size = extent(path);
  return path.contours.map(contour => trace(contour, 4 * divisions, size));
});
export type Tube = Rail & { readonly tube: number };
export const rails = (path: Path, divisions: number, join: string, start = 0, end = 1) => tracks(path, divisions).flatMap((track, tube) => {
  const way = end > start && rail(track, { join, steps: 4 * divisions, from: start * track.length, to: end * track.length });
  return way ? [{ ...way, tube }] : [];
});

export const wallId = ({ stride, contours }: Section, { contour, number }: Wall, tube = 0) => stride * (contours * tube + contour) + number;
export const capId = ({ islands }: Section, { number }: Cap, end: boolean, tube = 0) => -1 - 2 * (islands * tube + number) - (end ? 0 : 1);

function writer(vertices: number) {
  const position = new Float32Array(3 * vertices), normal = new Float32Array(3 * vertices);
  const uv = new Float32Array(2 * vertices), face = new Float32Array(vertices);
  let at = 0;
  return {
    vertex(x: number, y: number, z: number, nx: number, ny: number, nz: number, u: number, v: number, id: number) {
      const i = 3 * at, k = 2 * at;
      position[i] = x, position[i + 1] = y, position[i + 2] = z;
      normal[i] = nx, normal[i + 1] = ny, normal[i + 2] = nz;
      uv[k] = u, uv[k + 1] = v;
      face[at++] = id;
    },
    columns: () => ({
      position: position.subarray(0, 3 * at), normal: normal.subarray(0, 3 * at), uv: uv.subarray(0, 2 * at), face: face.subarray(0, at),
    }),
  };
}

function check(section: Section, vertices: number, tubes = 1) {
  if (section.stride * section.contours * tubes > lastFace) throw "The path has too many parts";
  if (vertices > mostVertices) throw "The surface has too many triangles";
}
const cells = ({ walls }: Section) => walls.reduce((sum, { stops }) => sum + stops.length - 1, 0);
const capVertices = ({ caps }: Section) => 2 * caps.reduce((sum, { triangles }) => sum + triangles.length, 0);

function capPoint({ box, x, y }: Section, point: number, end: boolean): Vector2 {
  const [left, bottom, width, height] = box ?? [0, 0, 1, 1], u = (x[point] - left) / width;
  return [end ? u : 1 - u, (y[point] - bottom) / height];
}
function writeCap(out: Writer, section: Section, cap: Cap, tube: number, end: boolean, place: (point: number, end: boolean) => Vector3, normal: Vector3) {
  const { triangles } = cap, id = capId(section, cap, end, tube);
  for (let i = 0; i < triangles.length; i += 3) for (const k of end ? [0, 1, 2] : [0, 2, 1]) {
    const point = triangles[i + k];
    out.vertex(...place(point, end), ...normal, ...capPoint(section, point, end), id);
  }
}
function capRecord(section: Section, cap: Cap, tube: number, end: boolean, name: string): Patch {
  const { corners } = cap, n = corners.length, id = capId(section, cap, end, tube), edge = (i: number) => end ? i : n - 1 - i;
  const number = section.islands * tube + cap.number, [, , width, height] = section.box ?? [0, 0, 1, 1];
  return {
    id, name: number ? name + " " + number : name, size: [width, height],
    corners: corners.map((_, i) => capPoint(section, corners[end ? i : (n - i) % n].point, end)),
    neighbors: corners.map((_, i) => {
      const { wall, step = 0, twin = 0 } = corners[edge(i)];
      return wall ? { face: wallId(section, wall, tube), edge: end ? 2 * (wall.stops.length - 1) - step : step } : { face: id, edge: edge(twin) };
    }),
  };
}
function rims({ caps }: Section) {
  const found = new Map<Wall, Rim>();
  for (const cap of caps) cap.corners.forEach(({ wall, step = 0 }, edge) => {
    if (!wall) return;
    let rim = found.get(wall);
    if (!rim) found.set(wall, rim = { cap, edges: [] });
    rim.edges[step] = edge;
  });
  return found;
}
function wallRecord(section: Section, wall: Wall, tube: number, way: Way, rim: Rim | undefined): Patch {
  const id = wallId(section, wall, tube), stopsOf = ({ stops }: Wall) => rim && !way.closed ? stops : [stops[0], stops[stops.length - 1]];
  const beside = (other: Wall | undefined, left: boolean) => other ? { face: wallId(section, other, tube), edge: (left ? 2 : 1) * stopsOf(other).length - 1 } : null;
  const along = (end: boolean) => way.closed ? [{ face: id, edge: end ? 0 : 2 }] : !rim ? [null]
    : rim.edges.map(edge => ({ face: capId(section, rim.cap, end, tube), edge: end ? edge : rim.cap.corners.length - 1 - edge }));
  const corners = (end: boolean) => stopsOf(wall).map(({ u }): Vector2 => [u, end ? way.to : way.from]);
  return {
    id, name: "Side " + id, size: [wall.length, way.length],
    corners: [...corners(false), ...corners(true).reverse()],
    neighbors: [...along(false), beside(wall.after, true), ...along(true).reverse(), beside(wall.before, false)],
  };
}

const prism = memo((section: Section) => {
  const { x, y, walls, caps } = section, vertices = 6 * cells(section) + capVertices(section);
  check(section, vertices);
  const out = writer(vertices), place = (point: number, end: boolean): Vector3 => [x[point], y[point], end ? 0.5 : -0.5];
  for (const cap of caps) for (const end of [true, false]) writeCap(out, section, cap, 0, end, place, [0, 0, end ? 1 : -1]);
  for (const wall of walls) {
    const id = wallId(section, wall);
    for (let i = 1; i < wall.stops.length; i++) {
      const a = wall.stops[i - 1], b = wall.stops[i];
      for (const [{ point, nx, ny, u }, v] of [[a, 0], [b, 0], [b, 1], [a, 0], [b, 1], [a, 1]] as const) out.vertex(...place(point, v > 0), nx, ny, 0, u, v, id);
    }
  }
  return { ...out.columns(), rim: rims(section) };
});

export const beveled = kept(inset, 2);

function rounded(section: Section, radius: number, steps: number, full: boolean) {
  const { top, rays } = beveled(section, radius), { walls, caps } = top, ends = capVertices(top);
  const straight = (point: number) => !full || rays[point].radius < radius;
  let vertices = ends;
  for (const wall of walls) for (let i = 1; i < wall.stops.length; i++) {
    for (let k = i - 1; k <= i; k++) {
      const { point } = wall.stops[k];
      if (straight(point)) vertices += 3;
      if (rays[point].radius) vertices += 6 * steps;
    }
  }
  check(section, vertices);
  const rim = rims(top), faces = caps.flatMap(cap => [true, false].map(end => capRecord(top, cap, 0, end, end ? "Front" : "Back")));
  const sides = walls.map(wall => wallRecord(top, wall, 0, { length: 0, from: 0, to: 1 }, rim.get(wall)));
  function build() {
    const out = writer(vertices), arc = profile(steps);
    for (const cap of caps) for (const end of [true, false]) {
      writeCap(out, top, cap, 0, end, point => [top.x[point], top.y[point], end ? 1 : -1], [0, 0, end ? 1 : -1]);
    }
    for (const wall of walls) {
      const id = wallId(section, wall);
      function put({ point, nx, ny, u }: Spot, layer: number) {
        const { across, rise, inset, drop, side, travel } = arc[layer], { x, y, dx, dy, radius: r } = rays[point];
        const height = 1 - drop * r / radius, v = 1 - travel * r / (2 * radius);
        out.vertex(x + dx * r * inset, y + dy * r * inset, side * height, nx * across, ny * across, rise, u, side * v, id);
      }
      for (let i = 1; i < wall.stops.length; i++) {
        const a = wall.stops[i - 1], b = wall.stops[i];
        for (let k = 0; k <= 2 * steps; k++) {
          if (k === steps ? straight(b.point) : rays[b.point].radius) put(a, k), put(b, k), put(b, k + 1);
          if (k === steps ? straight(a.point) : rays[a.point].radius) put(a, k), put(b, k + 1), put(a, k + 1);
        }
      }
    }
    return createSurface(out.columns(), []);
  }
  let columns: ReturnType<typeof build> | undefined;
  return (depth: number) => {
    const length = depth + (Math.PI - 2) * radius;
    return lateMesh(Surface.mesh!, () => {
      const { position: whole, uv: coordinates, normal, face } = columns ??= build(), position = whole.slice(), uv = coordinates.slice();
      const gap = depth / 2 - radius, share = Math.PI * radius / length;
      for (let i = 2; i < 3 * ends; i += 3) position[i] *= depth / 2;
      for (let i = 3 * ends + 2, j = 2 * ends + 1; i < position.length; i += 3, j += 2) {
        const front = uv[j] > 0, v = (1 - Math.abs(uv[j])) * share;
        position[i] = position[i] * radius + (front ? gap : -gap);
        uv[j] = front ? 1 - v : v;
      }
      return { position, uv, normal, face };
    }, vertices, { faces: [...faces, ...sides.map(({ size, ...side }): Patch => ({ ...side, size: [size[0], length] }))] }) as ReturnType<typeof createSurface>;
  };
}
const shapes = kept(rounded, 1);

export function extrude(section: Section, depth: number, bevel = 0, steps = 1) {
  if (depth > largest) throw "The surface is too large";
  const radius = radiusOf(section, depth, bevel);
  if (radius > 0) return shapes(section, radius, steps, radius === depth / 2)(depth);
  const { position: whole, normal, uv, face, rim } = prism(section), position = whole.slice(), { walls, caps } = section;
  for (let i = 2; i < position.length; i += 3) position[i] = whole[i] * depth;
  const way = { length: depth, from: 0, to: 1 };
  return createSurface({ position, normal, uv, face }, [
    ...caps.flatMap(cap => [true, false].map(end => capRecord(section, cap, 0, end, end ? "Front" : "Back"))),
    ...walls.map(wall => wallRecord(section, wall, 0, way, rim.get(wall))),
  ]);
}

export function rolled({ x, y }: { readonly x: readonly number[]; readonly y: readonly number[] }, degrees: number) {
  const [c, s] = transforms.from({ rotation: degrees }).x, turn = (x: number, y: number): Vector2 => [c * x - s * y, s * x + c * y], points = Array.from(x, (x, i) => turn(x, y[i]));
  return { turn, beside: points.map(point => point[0]), above: points.map(point => point[1]) };
}

export function carry({ beside, above }: Rolled, rail: Rail) {
  const lines = new Map<number, ReturnType<typeof column>>();
  const line = (point: number) => {
    const at = beside[point];
    let made = lines.get(at);
    if (!made) lines.set(at, made = column(rail, at));
    return made;
  };
  return { line, place: (point: number, ring: number): Vector3 => [line(point).x[ring], line(point).y[ring], above[point]] };
}

function writeWall(out: Writer, bands: readonly Band[], stops: readonly Stop[], id: number) {
  const count = stops.length, normals = new Float64Array(6 * count);
  const still = ({ x, y, v }: Stop, i: number) => x[i] === x[i + 1] && y[i] === y[i + 1] && v[i] === v[i + 1];
  function smooth(k: number, i: number, end: number) {
    const stop = stops[k], at = i + end, n = 6 * k + 3 * end;
    out.vertex(stop.x[at], stop.y[at], stop.z, normals[n], normals[n + 1], normals[n + 2], stop.u, stop.v[at], id);
  }
  function folded(k: number, i: number, fold: number) {
    const left = stops[k - 1].folds[i], both = left && stops[k].folds[i], inner = left ? k - 1 : k;
    const corners: readonly Vector2[] = [[k - 1, 0], [k, 0], [k, 1], [k - 1, 1]];
    for (const picks of !!left === fold > 0 ? [[0, 1, 3], [1, 2, 3]] : [[0, 1, 2], [0, 2, 3]]) {
      const own = picks.map(pick => corners[pick]), across = both || own.filter(([stop]) => stop === inner).length === 2;
      const places = own.map(([k, end]): Vector3 => [stops[k].x[i + end], stops[k].y[i + end], stops[k].z]), normal = across && flat(places[0], places[1], places[2]);
      own.forEach(([k, end], corner) => normal ? out.vertex(...places[corner], ...normal, stops[k].u, stops[k].v[i + end], id) : smooth(k, i, end));
    }
  }
  for (let i = 0; i < bands.length; i++) {
    const band = bands[i];
    for (let k = 0; k < count; k++) {
      const { across, up, side } = stops[k], way = band[side], rise = up * way[2], long = way[2] === 1 ? 1 : hypot(across, rise) || 1;
      for (let end = 0, n = 6 * k; end < 2; end++, n += 3) {
        const [x, y] = end ? way[1] : way[0];
        normals[n] = across * x / long, normals[n + 1] = across * y / long, normals[n + 2] = rise / long;
      }
    }
    for (let k = 1; k < count; k++) {
      const a = stops[k - 1], b = stops[k], fold = a.folds[i] || b.folds[i];
      if (fold) folded(k, i, fold);
      else if (!band.inner || !still(a, i) || !still(b, i)) {
        smooth(k - 1, i, 0), smooth(k, i, 0), smooth(k, i, 1);
        smooth(k - 1, i, 0), smooth(k, i, 1), smooth(k - 1, i, 1);
      }
    }
  }
}
function flat(a: Vector3, b: Vector3, c: Vector3) {
  const [one, two] = [b, c].map(end => vectors.minus(end, a)), normal = vectors.cross(one, two);
  return hypot(...normal) > 1e-9 * (hypot(...one) + hypot(...two)) ** 2 ? vectors.unit(normal) : null;
}

export function sweep(section: Section, rails: readonly Tube[], roll = 0) {
  const { caps, walls } = section, turned = rolled(section, roll), { turn, beside, above } = turned, columns = cells(section), rim = rims(section);
  const vertices = rails.reduce((sum, { bands, closed }) => sum + 6 * columns * bands.length + (closed ? 0 : capVertices(section)), 0);
  check(section, vertices, 1 + Math.max(0, ...rails.map(({ tube }) => tube)));
  const out = writer(vertices), faces: Patch[] = [];
  for (const rail of rails) {
    const { rings, bands, closed, tube, length } = rail, last = bands.length, carried = carry(turned, rail), { line } = carried;
    const place = (point: number, end: boolean) => carried.place(point, end ? last : 0);
    if (!closed) for (const cap of caps) for (const end of [true, false]) {
      const [lx, ly] = rings[end ? last : 0].left, away = end ? 1 : -1;
      writeCap(out, section, cap, tube, end, place, [away * ly + 0, 0 - away * lx, 0]);
      faces.push(capRecord(section, cap, tube, end, end ? "End" : "Start"));
    }
    for (const wall of walls) {
      writeWall(out, bands, wall.stops.map(({ point, nx, ny, u }): Stop => {
        const [across, up] = turn(nx, ny);
        return { ...line(point), z: above[point], u, across, up, side: beside[point] > 0 ? "left" : "right" };
      }), wallId(section, wall, tube));
      faces.push(wallRecord(section, wall, tube, { length, from: rings[0].v, to: rings[last].v, closed }, rim.get(wall)));
    }
  }
  return createSurface(out.columns(), faces);
}
