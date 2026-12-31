import type { Size, ValueOf, Vector2, Vector3 } from "@gemma/core";
import { choice, number, struct, vector, vectors } from "@gemma/core/internal.ts";
import { three } from "@gemma/graphics/matrices.ts";

export type Camera = ValueOf<typeof cameraShape>;
export type Lens = ValueOf<typeof lensShape>;
export type View = ReturnType<typeof seenBy>;
type State = "visible" | "outside" | "behind" | "near" | "far";
export const lenses = ["Perspective", "Orthographic"] as const;

const lens = { lens: choice(...lenses), angle: number(), height: number(), frame: vector(2), clip: vector(2), shift: vector(2) };
export const lensShape = struct(lens, "lens");
export const cameraShape = struct({ position: vector(3), target: vector(3), up: vector(3), ...lens }, "camera");
export const optics: Lens = { lens: "Perspective", angle: 40, height: 600, frame: [1920, 1080], clip: [10, 100_000], shift: [0, 0] };
export const cameras = {
  from(given: Partial<Camera> = {}): Camera {
    const { position = [500, 400, 700], target = [0, 0, 0], up = [0, 1, 0], lens = optics.lens, angle = optics.angle, height = optics.height, frame = [...optics.frame], clip = [...optics.clip], shift = [...optics.shift], ...rest } = given;
    return { ...rest, position, target, up, lens, angle, height, frame, clip, shift };
  },
};
export const stand = cameras.from();

const parking = 1000;
const slack = 1e-9;

const { cross, dot, minus, mix, plus, times, unit } = vectors;
const tangent = (angle: number) => Math.tan(angle * Math.PI / 360);

export function aim(eye: Vector3, target: Vector3, up: Vector3) {
  const sight = minus(target, eye), forward = unit(sight);
  if (!forward) return null;
  const upright = unit(up), level = upright && cross(forward, upright);
  const side = (level && Math.hypot(...level) >= 1e-6 ? unit(level) : null) ?? unit(Math.abs(forward[0]) < 0.9 ? cross(cross(forward, [1, 0, 0]), forward) : cross(forward, [0, 1, 0]));
  const rise = side && unit(cross(side, forward));
  return side && rise && { right: side, up: rise, forward, distance: Math.hypot(...sight) };
}

const isPositive = (pair: Vector2) => pair.every(n => Number.isFinite(n) && n > 0);
export function lensFault({ lens, angle, height, frame, clip }: Omit<Lens, "shift">) {
  if (!isPositive(frame)) return "The picture size must be above 0";
  if (!isPositive(clip) || clip[0] >= clip[1]) return "Near must be above 0 and below Far";
  if (lens === "Perspective") return angle > 0 && angle < 180 ? null : "The view angle must be above 0 and below 180";
  return height > 0 ? null : "The view height must be above 0";
}

function seenBy(camera: Camera) {
  const { position: eye, target, up, lens, angle, height, frame, clip, shift } = camera;
  const pose = aim(eye, target, up), fault = lensFault({ lens, angle, height, frame, clip }), [near, far] = clip;
  if (!pose) throw "Position and Target are the same point";
  if (fault) throw fault;
  return { eye, ...pose, ...lens === "Perspective" ? { angle, height: 2 * pose.distance * tangent(angle) } : { angle: 0, height }, frame, near, far, shift };
}

const known = new WeakMap<Camera, View>();
export function viewOf(camera: Camera): View {
  const found = known.get(camera);
  if (found) return found;
  const view = seenBy(camera);
  if (Object.isFrozen(camera) && Object.values(camera).every(Object.isFrozen)) known.set(camera, view);
  return view;
}

export function depthMatrix(camera: View, from: Vector3, near: number, far: number) {
  const { eye, right, up, forward, angle, frame, shift } = camera, scale = 2 * scaleAt(camera, 1), away = minus(from, eye);
  const row = (axis: Vector3, size: number, offset = 0) => [...times(axis, size), offset + dot(axis, away) * size];
  const side = (axis: Vector3, i: 0 | 1) => angle ? row(plus(times(axis, scale / frame[i]), forward, -2 * shift[i]), 1) : row(axis, scale / frame[i], -2 * shift[i]);
  const deep = angle ? near / (far - near) : 1 / (far - near), start = angle ? near / (1 - near / far) : far / (far - near);
  const rows = [side(right, 0), side(up, 1), row(forward, -deep, start), angle ? row(forward, 1) : [0, 0, 0, 1]];
  return [0, 1, 2, 3].flatMap(column => rows.map(row => row[column]));
}

function coordinates({ eye: [ex, ey, ez], right: [rx, ry, rz], up: [ux, uy, uz], forward: [fx, fy, fz] }: View) {
  return (point: Vector3, at: [number, number, number] = [0, 0, 0]) => {
    const x = point[0] - ex, y = point[1] - ey, z = point[2] - ez;
    at[0] = x * rx + y * ry + z * rz;
    at[1] = x * ux + y * uy + z * uz;
    at[2] = x * fx + y * fy + z * fz;
    return at;
  };
}

export function scaleAt({ angle, height, frame }: Pick<View, "angle" | "height" | "frame">, depth: number) {
  return frame[1] / (angle ? 2 * tangent(angle) * depth : height);
}

export const centerOf = ({ frame, shift }: Pick<View, "frame" | "shift">): Vector2 => [frame[0] * (0.5 - shift[0]), frame[1] * (0.5 + shift[1])];

function placement(camera: View) {
  const [across, down] = centerOf(camera), limit = parking * camera.frame[1], flat = camera.angle ? 0 : scaleAt(camera, 1);
  return (at: Vector3, position: [number, number] = [0, 0]): Vector2 => {
    const x = at[0], y = at[1], depth = at[2], scale = flat || scaleAt(camera, depth);
    if (camera.angle) {
      const reach = Math.hypot(x, y);
      if (!(depth > 0 && reach * scale < limit)) {
        position[0] = across + (reach > 0 ? x / reach : 0) * limit;
        position[1] = down + (reach > 0 ? -y / reach : 1) * limit;
        return position;
      }
    }
    position[0] = across + x * scale;
    position[1] = down - y * scale;
    return position;
  };
}

export function projector(camera: View) {
  const { near, far, frame: [width, height] } = camera, local = coordinates(camera), place = placement(camera);
  const at: [number, number, number] = [0, 0, 0], position: [number, number] = [0, 0];
  const seen = { position: position as Vector2, depth: 0, state: "visible" as State };
  return (point: Vector3) => {
    const depth = local(point, at)[2] + 0;
    place(at, position);
    const inside = position[0] >= -slack * width && position[0] <= (1 + slack) * width && position[1] >= -slack * height && position[1] <= (1 + slack) * height;
    seen.depth = depth;
    seen.state = depth <= 0 ? "behind" : depth < near * (1 - slack) ? "near" : depth > far * (1 + slack) ? "far"
      : inside ? "visible" : "outside";
    return seen;
  };
}

export function project(camera: View, point: Vector3) {
  return projector(camera)(point);
}

export function trim<V extends Vector2 | Vector3>(from: V, to: V, planes: readonly ((point: V) => number)[]) {
  let start = 0, end = 1;
  for (const plane of planes) {
    const a = plane(from), b = plane(to);
    if (a < 0 && b < 0) return null;
    if (a < 0) start = Math.max(start, a / (a - b));
    else if (b < 0) end = Math.min(end, a / (a - b));
  }
  if (!(start < end)) return null;
  return [mix(from, to, start), mix(from, to, end)] as const;
}

export function projectLine(camera: View, from: Vector3, to: Vector3) {
  const { near, far } = camera, local = coordinates(camera), place = placement(camera);
  const ends = trim(local(from), local(to), [p => p[2] - near, p => far - p[2]]);
  return ends && [place(ends[0]), place(ends[1])] as const;
}

export function unproject(camera: View, [x, y]: Vector2, depth: number) {
  const { eye, right, up, forward } = camera, [across, down] = centerOf(camera), size = 1 / scaleAt(camera, depth);
  return three(i => eye[i] + forward[i] * depth + ((x - across) * right[i] + (down - y) * up[i]) * size);
}

export function mapFits({ frame }: Pick<View, "frame">, { width, height }: Size) {
  return Math.abs(width - height * frame[0] / frame[1]) <= 1 + slack;
}

export function mapSize({ frame }: Pick<View, "frame">, share = 1): Size {
  const [wide, high] = frame, short = Math.max(1, Math.round(Math.min(wide, high) * share));
  const long = Math.max(1, Math.round(short * Math.max(wide, high) / Math.min(wide, high)));
  return wide < high ? { width: short, height: long } : { width: long, height: short };
}

export function covered(camera: View, { width, height }: Size, depths: ArrayLike<number>, { position, depth }: { readonly position: Vector2; readonly depth: number }, margin = 0) {
  const around = (n: number, size: number, count: number) => {
    const first = Math.floor(n / size * count - 0.5);
    return [first, first + 1].map(i => Math.max(0, Math.min(count - 1, i)));
  };
  const [w, h] = camera.frame;
  let surface = -Infinity;
  for (const row of around(position[1], h, height))
    for (const column of around(position[0], w, width)) surface = Math.max(surface, depths[row * width + column]);
  const pixel = h / height / scaleAt(camera, depth);
  return depth > surface + pixel + margin;
}
