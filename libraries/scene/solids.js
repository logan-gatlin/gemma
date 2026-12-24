import { createSurface } from "./surface.js";
import { column, rail } from "./rail.js";
import { section } from "./section.js";
import { extent, largest, trace } from "./trace.js";

const { cos, hypot, sin } = Math;
const lastFace = 2 ** 24;
const mostVertices = 1.5e6;

export function kept(build, limit = 8) {
  const known = new WeakMap(), numbers = new WeakMap();
  let count = 0;
  const name = value => {
    if (typeof value !== "object") return value;
    if (!numbers.has(value)) numbers.set(value, count++);
    return "#" + numbers.get(value);
  };
  return (path, ...settings) => {
    const recent = known.get(path) ?? new Map(), key = settings.map(name).join();
    const result = recent.get(key) ?? build(path, ...settings);
    recent.delete(key);
    recent.set(key, result);
    if (recent.size > limit) recent.delete(recent.keys().next().value);
    known.set(path, recent);
    return result;
  };
}

export const sections = kept((path, divisions, open = false) => section(path, 4 * divisions, { open }));
export const tracks = kept((path, divisions) => {
  const size = extent(path);
  return path.contours.map(contour => trace(contour, 4 * divisions, size));
});
export const rails = (path, divisions, join, start = 0, end = 1) => tracks(path, divisions).flatMap((track, tube) => {
  const way = end > start && rail(track, { join, steps: 4 * divisions, from: start * track.length, to: end * track.length });
  return way ? [{ ...way, tube }] : [];
});

export const wallId = ({ stride, contours }, { contour, number }, tube = 0) => stride * (contours * tube + contour) + number;
export const capId = ({ islands }, { number }, end, tube = 0) => -1 - 2 * (islands * tube + number) - (end ? 0 : 1);

function writer(vertices) {
  const position = new Float32Array(3 * vertices), normal = new Float32Array(3 * vertices);
  const uv = new Float32Array(2 * vertices), face = new Float32Array(vertices);
  let at = 0;
  return {
    vertex(x, y, z, nx, ny, nz, u, v, id) {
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

function check(section, vertices, tubes = 1) {
  if (section.stride * section.contours * tubes > lastFace) throw "The path has too many parts.";
  if (vertices > mostVertices) throw "The surface has too many triangles.";
}
const cells = ({ walls }) => walls.reduce((sum, { stops }) => sum + stops.length - 1, 0);
const capVertices = ({ caps }) => 2 * caps.reduce((sum, { triangles }) => sum + triangles.length, 0);

function capPoint({ box: [left, bottom, width, height], x, y }, point, end) {
  const u = (x[point] - left) / width;
  return [end ? u : 1 - u, (y[point] - bottom) / height];
}
function writeCap(out, section, cap, tube, end, place, normal) {
  const { triangles } = cap, id = capId(section, cap, end, tube);
  for (let i = 0; i < triangles.length; i += 3) for (const k of end ? [0, 1, 2] : [0, 2, 1]) {
    const point = triangles[i + k];
    out.vertex(...place(point, end), ...normal, ...capPoint(section, point, end), id);
  }
}
function capRecord(section, cap, tube, end, name, place) {
  const { corners } = cap, n = corners.length, id = capId(section, cap, end, tube), edge = i => end ? i : n - 1 - i;
  const number = section.islands * tube + cap.number;
  return {
    id, name: number ? name + " " + number : name, size: section.box.slice(2),
    corners: corners.map((_, i) => {
      const { point } = corners[end ? i : (n - i) % n];
      return { uv: capPoint(section, point, end), position: place(point, end) };
    }),
    neighbors: corners.map((_, i) => {
      const { wall, step, twin } = corners[edge(i)];
      return wall ? { face: wallId(section, wall, tube), edge: end ? 2 * (wall.stops.length - 1) - step : step } : { face: id, edge: edge(twin) };
    }),
  };
}
function rims({ caps }) {
  const found = new Map();
  for (const cap of caps) cap.corners.forEach(({ wall, step }, edge) => {
    if (!wall) return;
    if (!found.has(wall)) found.set(wall, { cap, edges: [] });
    found.get(wall).edges[step] = edge;
  });
  return found;
}
function wallRecord(section, wall, tube, way, rim, place) {
  const id = wallId(section, wall, tube), stopsOf = ({ stops }) => rim && !way.closed ? stops : [stops[0], stops.at(-1)];
  const beside = (other, left) => other ? { face: wallId(section, other, tube), edge: (left ? 2 : 1) * stopsOf(other).length - 1 } : null;
  const along = end => way.closed ? [{ face: id, edge: end ? 0 : 2 }] : !rim ? [null]
    : rim.edges.map(edge => ({ face: capId(section, rim.cap, end, tube), edge: end ? edge : rim.cap.corners.length - 1 - edge }));
  const corners = end => stopsOf(wall).map(({ point, u }) => ({ uv: [u, end ? way.to : way.from], position: place(point, end) }));
  return {
    id, name: "Side " + id, size: [wall.length, way.length],
    corners: [...corners(false), ...corners(true).reverse()],
    neighbors: [...along(false), beside(wall.after, true), ...along(true).reverse(), beside(wall.before, false)],
  };
}

const prisms = new WeakMap();
function prism(section) {
  if (prisms.has(section)) return prisms.get(section);
  const { x, y, walls, caps } = section, vertices = 6 * cells(section) + capVertices(section);
  check(section, vertices);
  const out = writer(vertices), place = (point, end) => [x[point], y[point], end ? 0.5 : -0.5];
  for (const cap of caps) for (const end of [true, false]) writeCap(out, section, cap, 0, end, place, [0, 0, end ? 1 : -1]);
  for (const wall of walls) {
    const id = wallId(section, wall);
    for (let i = 1; i < wall.stops.length; i++) {
      const a = wall.stops[i - 1], b = wall.stops[i];
      for (const [{ point, nx, ny, u }, v] of [[a, 0], [b, 0], [b, 1], [a, 0], [b, 1], [a, 1]]) out.vertex(...place(point, v), nx, ny, 0, u, v, id);
    }
  }
  prisms.set(section, { ...out.columns(), rim: rims(section) });
  return prisms.get(section);
}

export function extrude(section, depth) {
  if (depth > largest) throw "The surface is too large.";
  const { position: whole, normal, uv, face, rim } = prism(section), position = whole.slice(), { x, y, walls, caps } = section;
  for (let i = 2; i < position.length; i += 3) position[i] = whole[i] * depth;
  const place = (point, end) => [x[point], y[point], (end ? 0.5 : -0.5) * depth], way = { length: depth, from: 0, to: 1 };
  return {
    mesh: createSurface({ position, normal, uv, face }),
    faces: [
      ...caps.flatMap(cap => [true, false].map(end => capRecord(section, cap, 0, end, end ? "Front" : "Back", place))),
      ...walls.map(wall => wallRecord(section, wall, 0, way, rim.get(wall), place)),
    ],
  };
}

export function rolled({ x, y }, degrees) {
  const angle = degrees * Math.PI / 180, quarter = Number.isInteger(degrees / 90) ? ((degrees / 90 % 4) + 4) % 4 : null;
  const c = quarter === null ? cos(angle) : [1, 0, -1, 0][quarter], s = quarter === null ? sin(angle) : [0, 1, 0, -1][quarter];
  const turn = (x, y) => [c * x - s * y, s * x + c * y], points = Array.from(x, (x, i) => turn(x, y[i]));
  return { turn, beside: points.map(point => point[0]), above: points.map(point => point[1]) };
}

export function carry({ beside, above }, rail) {
  const lines = new Map();
  const line = point => {
    const at = beside[point];
    if (!lines.has(at)) lines.set(at, column(rail, at));
    return lines.get(at);
  };
  return { line, place: (point, ring) => [line(point).x[ring], line(point).y[ring], above[point]] };
}

function writeWall(out, bands, stops, id) {
  const count = stops.length, normals = new Float64Array(6 * count);
  const still = ({ x, y, v }, i) => x[i] === x[i + 1] && y[i] === y[i + 1] && v[i] === v[i + 1];
  function smooth(k, i, end) {
    const stop = stops[k], at = i + end, n = 6 * k + 3 * end;
    out.vertex(stop.x[at], stop.y[at], stop.z, normals[n], normals[n + 1], normals[n + 2], stop.u, stop.v[at], id);
  }
  function folded(k, i, fold) {
    const left = stops[k - 1].folds[i], both = left && stops[k].folds[i], inner = left ? k - 1 : k;
    const corners = [[k - 1, 0], [k, 0], [k, 1], [k - 1, 1]];
    for (const picks of !!left === fold > 0 ? [[0, 1, 3], [1, 2, 3]] : [[0, 1, 2], [0, 2, 3]]) {
      const own = picks.map(pick => corners[pick]), across = both || own.filter(([stop]) => stop === inner).length === 2;
      const places = own.map(([k, end]) => [stops[k].x[i + end], stops[k].y[i + end], stops[k].z]), normal = across && flat(...places);
      own.forEach(([k, end], corner) => normal ? out.vertex(...places[corner], ...normal, stops[k].u, stops[k].v[i + end], id) : smooth(k, i, end));
    }
  }
  for (let i = 0; i < bands.length; i++) {
    const band = bands[i];
    for (let k = 0; k < count; k++) {
      const { across, up, side } = stops[k], way = band[side], rise = up * way[2], long = way[2] === 1 ? 1 : hypot(across, rise) || 1;
      for (let end = 0, n = 6 * k; end < 2; end++, n += 3)
        normals[n] = across * way[end][0] / long, normals[n + 1] = across * way[end][1] / long, normals[n + 2] = rise / long;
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
function flat(a, b, c) {
  const [ux, uy, uz] = b.map((n, i) => n - a[i]), [wx, wy, wz] = c.map((n, i) => n - a[i]);
  const n = [uy * wz - uz * wy, uz * wx - ux * wz, ux * wy - uy * wx], long = hypot(...n);
  return long > 1e-9 * (hypot(ux, uy, uz) + hypot(wx, wy, wz)) ** 2 ? n.map(n => n / long) : null;
}

export function sweep(section, rails, roll = 0) {
  const { caps, walls } = section, turned = rolled(section, roll), { turn, beside, above } = turned, columns = cells(section), rim = rims(section);
  const vertices = rails.reduce((sum, { bands, closed }) => sum + 6 * columns * bands.length + (closed ? 0 : capVertices(section)), 0);
  check(section, vertices, 1 + Math.max(0, ...rails.map(({ tube }) => tube)));
  const out = writer(vertices), faces = [];
  for (const rail of rails) {
    const { rings, bands, closed, tube, length } = rail, last = bands.length, carried = carry(turned, rail), { line } = carried;
    const place = (point, end) => carried.place(point, end ? last : 0);
    if (!closed) for (const cap of caps) for (const end of [true, false]) {
      const [lx, ly] = rings[end ? last : 0].left, away = end ? 1 : -1;
      writeCap(out, section, cap, tube, end, place, [away * ly + 0, 0 - away * lx, 0]);
      faces.push(capRecord(section, cap, tube, end, end ? "End" : "Start", place));
    }
    for (const wall of walls) {
      writeWall(out, bands, wall.stops.map(({ point, nx, ny, u }) => {
        const [across, up] = turn(nx, ny);
        return { ...line(point), z: above[point], u, across, up, side: beside[point] > 0 ? "left" : "right" };
      }), wallId(section, wall, tube));
      faces.push(wallRecord(section, wall, tube, { length, from: rings[0].v, to: rings[last].v, closed }, rim.get(wall), place));
    }
  }
  return { mesh: createSurface(out.columns()), faces };
}
