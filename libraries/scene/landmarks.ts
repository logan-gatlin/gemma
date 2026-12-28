import { glance, type Picture, type Vector2, type Vector3 } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { pixelsAs } from "@gemma/graphics/pass.ts";
import { paint } from "./painting.ts";
import { landmarkMap } from "./picking.ts";
import { sized, studio } from "./portrait.ts";
import { standard, thingsOf, type Wired } from "./shapes.ts";
import { project, scaleAt, unproject } from "./view.ts";

export const room = { width: 360, height: 218, rim: 22 };
export type Model = ReturnType<typeof modelView>;
const { abs, floor, hypot, min } = Math;

function drawModel(model: NonNullable<Wired[number]>, view: Vector2) {
  const things = thingsOf([model]).filter(thing => thing !== null), pose = studio(things, view, room);
  if (!pose) return null;
  const { camera, lamps } = pose, { image } = paint(camera, sized(room), things, lamps, standard);
  return { camera, image, ...landmarkMap(camera, things, { width: 165, height: 100 }) };
}

const preview = memo((model: NonNullable<Wired[number]>) => {
  let last: { view: Vector2; result: ReturnType<typeof drawModel> } | undefined;
  return (view: Vector2) => {
    if (!last || view[0] !== last.view[0] || view[1] !== last.view[1]) last = { view, result: drawModel(model, view) };
    return last.result;
  };
});

export const modelView = (model: Wired[number], view: Vector2) => model ? preview(model)(view) : null;

const crease = Math.cos(Math.PI / 6);
const circle = Array.from({ length: 24 }, (_, i) => {
  const a = i * Math.PI / 12;
  return [4 * Math.cos(a), 4 * Math.sin(a)] as const;
});
const samples = new WeakMap<Picture, Float32Array>();
function read(picture: Picture, format: "r32f" | "rg32f") {
  const known = samples.get(picture);
  if (known) return known;
  const map = glance(picture);
  if (!map || map.width !== picture.width || map.height !== picture.height) return null;
  const data = pixelsAs(map, format);
  samples.set(picture, data);
  return data;
}

export function picker(model: NonNullable<Model>) {
  const { camera } = model, { width, height } = model.depth;
  const sx = width / room.width, sy = height / room.height;
  const depth = read(model.depth, "r32f"), slope = read(model.slope, "rg32f"), which = read(model.which, "rg32f"), corner = read(model.corner, "rg32f");
  if (!depth) return null;
  const scale = scaleAt(camera, 1) * sy, slack = 0.05 / scale;
  const index = (x: number, y: number) => x >= 0 && y >= 0 && x < width && y < height ? floor(y) * width + floor(x) : -1;
  const onModel = (i: number) => depth[i] > 0 && depth[i] < Math.fround(camera.far);
  const plane = (i: number, x: number, y: number) => slope ? depth[i] + slope[2 * i] * (x - i % width - 0.5) + slope[2 * i + 1] * (y - floor(i / width) - 0.5) : depth[i];
  const front = (x: number, y: number, reach = 1) => {
    let near = Infinity;
    for (const u of [x - reach, x, x + reach]) for (const v of [y - reach, y, y + reach]) {
      const i = index(u, v);
      if (onModel(i)) near = min(near, plane(i, x, y));
    }
    return near;
  };
  function sharp(hit: number, x: number, y: number, z: number) {
    if (!slope || !which) return false;
    const sides = circle.map(([dx, dy]) => {
      const i = index(x + dx, y + dy);
      if (!onModel(i) || which[2 * i] !== which[2 * hit] || which[2 * i + 1] !== which[2 * hit + 1]) return null;
      if (abs(plane(i, x, y) - z) > slack) return undefined;
      const a = slope[2 * i] * scale, b = slope[2 * i + 1] * scale;
      return { a, b, length: hypot(a, b, 1) };
    });
    const edges: number[] = [];
    sides.forEach((p, i) => {
      const q = sides[(i + 1) % sides.length];
      if (p === undefined || q === undefined) return;
      if (p && q ? p.a * q.a + p.b * q.b + 1 < crease * p.length * q.length : p !== q) edges.push(i);
    });
    return edges.length >= 3 || edges.length === 2 && abs(edges[1] - edges[0] - sides.length / 2) >= 2;
  }
  const visible = (point: Vector3) => {
    const { state, position, depth } = project(camera, point);
    return state === "visible" && abs(front(position[0] * sx, position[1] * sy) - depth) < slack ? position : null;
  };
  const pick = (spot: Vector2) => {
    const x = spot[0] * sx, y = spot[1] * sy, radius = 8 * sy, search = Math.ceil(radius) + 1;
    let nearest = radius, best = Infinity, found: Vector3 | null = null;
    if (corner && slope && which) for (let v = floor(y) - search; v <= y + search; v++) for (let u = floor(x) - search; u <= x + search; u++) {
      const i = index(u, v);
      if (!onModel(i)) continue;
      const a = corner[2 * i], b = corner[2 * i + 1], distance = hypot(x - a, y - b);
      if (a < 0 || b < 0 || distance > nearest + 1e-3) continue;
      const z = plane(i, a, b);
      if (abs(nearest - distance) < 1e-3 && z >= best) continue;
      if (abs(front(a, b) - z) >= slack || !sharp(i, a, b, z)) continue;
      nearest = distance;
      best = z;
      found = unproject(camera, [a / sx, b / sy], z);
    }
    if (found) return found;
    const z = front(x, y, 1e-6);
    return Number.isFinite(z) ? unproject(camera, spot, z) : null;
  };
  return { pick, visible };
}
