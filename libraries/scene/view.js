import { choice, number, struct, vector, vectors } from "@gemma/core";

export const lenses = ["Perspective", "Orthographic"];

export const lensShape = struct({
  projection: choice(...lenses), angle: number(), height: number(), frame: vector(2), clip: vector(2),
}, "lens");
export const stand = { position: [500, 400, 700], target: [0, 0, 0] };
export const optics = { angle: 40, height: 600, frame: [1920, 1080], clip: [10, 100_000] };
const positivePair = pair => Array.isArray(pair) && pair.length === 2 && pair.every(n => Number.isFinite(n) && n > 0);

export const cameraShape = struct({
  lens: choice(...lenses),
  eye: vector(3), right: vector(3), up: vector(3), forward: vector(3),
  distance: number(), angle: number(), height: number(),
  frame: vector(2), near: number(), far: number(),
  matrix: vector(16),
}, "camera");

const parking = 1000;
const slack = 1e-9;

const { cross, dot, minus, mix, times, unit } = vectors;
const tangent = angle => Math.tan(angle * Math.PI / 360);

export function aim(eye, target, up) {
  const sight = minus(target, eye), forward = unit(sight);
  if (!forward) return null;
  const upright = unit(up);
  let side = upright && unit(cross(forward, upright));
  if (!side || Math.hypot(...cross(forward, upright)) < 1e-6)
    side = Math.abs(forward[0]) < 0.9 ? unit(cross(cross(forward, [1, 0, 0]), forward)) : unit(cross(forward, [0, 1, 0]));
  return { right: side, up: unit(cross(side, forward)), forward, distance: Math.hypot(...sight) };
}

export function lensFault({ lens, angle, height, frame, clip }) {
  if (!positivePair(frame)) return "Invalid frame";
  if (!positivePair(clip) || clip[0] >= clip[1]) return "Invalid clipping planes";
  if (lens === "Perspective") return angle > 0 && angle < 180 ? undefined : "Angle must be 0 to 180°";
  return height > 0 ? undefined : "Height must be above 0";
}

export function cameraFault(settings) {
  const { position, target, up } = settings;
  return position && target && aim(position, target, up) ? lensFault(settings) : "Position is on target";
}

export function createCamera(settings) {
  if (cameraFault(settings)) return null;
  const { position, target, up, lens, frame, clip: [near, far] } = settings;
  const pose = aim(position, target, up), perspective = lens === "Perspective";
  const angle = perspective ? settings.angle : 0;
  const height = perspective ? 2 * pose.distance * tangent(angle) : settings.height;
  const camera = { lens, eye: position, ...pose, angle, height, frame, near, far };
  return { ...camera, matrix: matrixOf(camera) };
}

export const plain = createCamera({ ...stand, up: [0, 1, 0], lens: lenses[0], ...optics });

function matrixOf({ eye, right, up, forward, angle, height, frame, near, far }) {
  const half = angle ? tangent(angle) : height / 2, aspect = frame[0] / frame[1];
  const deep = angle ? far / (far - near) : 1 / (far - near);
  const row = (axis, scale, offset = 0) => [...times(axis, scale), offset - dot(axis, eye) * scale];
  const rows = [
    row(right, 1 / (half * aspect)), row(up, 1 / half), row(forward, deep, -near * deep),
    angle ? row(forward, 1) : [0, 0, 0, 1],
  ];
  return [0, 1, 2, 3].flatMap(column => rows.map(row => row[column] + 0));
}

export function depthMatrix(camera, from, near, far) {
  const { eye, right, up, forward, angle, frame } = camera, scale = 2 * scaleAt(camera, 1), away = minus(from, eye);
  const row = (axis, size, offset = 0) => [...times(axis, size), offset + dot(axis, away) * size];
  const deep = angle ? near / (far - near) : 1 / (far - near), start = angle ? near / (1 - near / far) : far / (far - near);
  const rows = [row(right, scale / frame[0]), row(up, scale / frame[1]), row(forward, -deep, start), angle ? row(forward, 1) : [0, 0, 0, 1]];
  return [0, 1, 2, 3].flatMap(column => rows.map(row => row[column]));
}

function local(camera, point) {
  const ray = minus(point, camera.eye);
  return [dot(ray, camera.right), dot(ray, camera.up), dot(ray, camera.forward)];
}

export function scaleAt({ angle, height, frame }, depth) {
  return frame[1] / (angle ? 2 * tangent(angle) * depth : height);
}

function place(camera, [x, y, depth]) {
  const { angle, frame: [width, height] } = camera;
  const reach = Math.hypot(x, y), scale = scaleAt(camera, depth), limit = parking * height;
  if (angle && !(depth > 0 && reach * scale < limit)) {
    const [dx, dy] = reach > 0 ? [x / reach, -y / reach] : [0, 1];
    return [width / 2 + dx * limit, height / 2 + dy * limit];
  }
  return [width / 2 + x * scale, height / 2 - y * scale];
}

export function project(camera, point) {
  const { near, far, frame } = camera, at = local(camera, point), depth = at[2] + 0;
  const position = place(camera, at);
  const inside = position.every((n, i) => n >= -slack * frame[i] && n <= (1 + slack) * frame[i]);
  const state = depth <= 0 ? "behind" : depth < near * (1 - slack) ? "near" : depth > far * (1 + slack) ? "far"
    : inside ? "visible" : "outside";
  return { position, depth, state };
}

export function trim(from, to, planes) {
  let start = 0, end = 1;
  for (const plane of planes) {
    const a = plane(from), b = plane(to);
    if (a < 0 && b < 0) return null;
    if (a < 0) start = Math.max(start, a / (a - b));
    else if (b < 0) end = Math.min(end, a / (a - b));
  }
  if (!(start < end)) return null;
  return [start, end].map(share => mix(from, to, share));
}

export function projectLine(camera, from, to) {
  const { near, far } = camera;
  return trim(local(camera, from), local(camera, to), [p => p[2] - near, p => far - p[2]])
    ?.map(p => place(camera, p)) ?? null;
}

export function unproject(camera, [x, y], depth) {
  const { eye, right, up, forward, frame: [width, height] } = camera, size = 1 / scaleAt(camera, depth);
  return eye.map((n, i) => n + forward[i] * depth + ((x - width / 2) * right[i] + (height / 2 - y) * up[i]) * size);
}

export function mapFits({ frame }, { width, height }) {
  return Math.abs(width - height * frame[0] / frame[1]) <= 1 + slack;
}

export function mapSize({ frame }, share = 1) {
  const [wide, high] = frame, short = Math.max(1, Math.round(Math.min(wide, high) * share));
  const long = Math.max(1, Math.round(short * Math.max(wide, high) / Math.min(wide, high)));
  return wide < high ? { width: short, height: long } : { width: long, height: short };
}

export function covered(camera, { width, height }, depths, { position, depth }, tolerance = 0) {
  const around = (n, size, count) => {
    const first = Math.floor(n / size * count - 0.5);
    return [first, first + 1].map(i => Math.max(0, Math.min(count - 1, i)));
  };
  const [w, h] = camera.frame;
  let surface = -Infinity;
  for (const row of around(position[1], h, height))
    for (const column of around(position[0], w, width)) surface = Math.max(surface, depths[row * width + column]);
  const pixel = h / height / scaleAt(camera, depth);
  return depth > surface + pixel + tolerance;
}
