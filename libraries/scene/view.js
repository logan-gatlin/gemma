import { choice, number, struct, vector } from "@gemma/core";

export const lenses = ["Perspective", "Orthographic"];

export const lensShape = struct({
  projection: choice(...lenses), angle: number(), height: number(), frame: vector(2), clip: vector(2),
});
export const optics = { angle: 40, height: 6, frame: [1920, 1080], clip: [0.1, 1000] };
const positivePair = pair => Array.isArray(pair) && pair.length === 2 && pair.every(n => Number.isFinite(n) && n > 0);
export const validFrame = positivePair;
export const validClip = pair => positivePair(pair) && pair[0] < pair[1];

export const cameraShape = struct({
  lens: choice(...lenses),
  eye: vector(3), right: vector(3), up: vector(3), forward: vector(3),
  distance: number(), angle: number(), height: number(),
  frame: vector(2), near: number(), far: number(),
  matrix: vector(16),
});

export const parking = 1000;
const slack = 1e-9;

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const minus = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
function unit(v) {
  const length = Math.hypot(...v);
  return length > 0 && Number.isFinite(length) ? v.map(n => n / length + 0) : null;
}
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
  if (lens == null) return "No lens";
  if (!validFrame(frame)) return "Invalid frame";
  if (!validClip(clip)) return "Invalid clipping planes";
  if (lens === "Perspective") {
    if (angle == null) return "No view angle";
    if (!(angle > 0 && angle < 180)) return "Angle must be 0 to 180°";
  } else {
    if (height == null) return "No view height";
    if (!(height > 0)) return "Height must be above 0";
  }
}

export function cameraFault(settings) {
  const { eye, target, up } = settings;
  if (!eye) return "No position";
  if (!target) return "No target";
  if (!up) return "No up";
  if (!aim(eye, target, up)) return "Position is on target";
  return lensFault(settings);
}

export function createCamera(settings) {
  if (cameraFault(settings)) return null;
  const { eye, target, up, lens, frame, clip: [near, far] } = settings;
  const pose = aim(eye, target, up), perspective = lens === "Perspective";
  const angle = perspective ? settings.angle : 0;
  const height = perspective ? 2 * pose.distance * tangent(angle) : settings.height;
  const camera = { lens, eye, ...pose, angle, height, frame, near, far };
  return { ...camera, matrix: matrixOf(camera) };
}

function matrixOf({ eye, right, up, forward, angle, height, frame, near, far }) {
  const half = angle ? tangent(angle) : height / 2, aspect = frame[0] / frame[1];
  const deep = angle ? far / (far - near) : 1 / (far - near);
  const row = (axis, scale, offset = 0) => [...axis.map(n => n * scale), offset - dot(axis, eye) * scale];
  const rows = [
    row(right, 1 / (half * aspect)), row(up, 1 / half), row(forward, deep, -near * deep),
    angle ? row(forward, 1) : [0, 0, 0, 1],
  ];
  return [0, 1, 2, 3].flatMap(column => rows.map(row => row[column] + 0));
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
  return [start, end].map(t => from.map((n, i) => n + (to[i] - n) * t));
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

export function depthFromBuffer({ angle, near, far }, z) {
  return angle ? near * far / (far - z * (far - near)) : near + z * (far - near);
}
