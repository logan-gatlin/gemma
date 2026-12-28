import type { Numbers, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import type { View } from "./view.ts";

type Span = [low: number, high: number];
interface Plane { readonly way: Vector3; readonly at: number }
export interface Room { readonly middle: Numbers; readonly reach: Numbers; readonly flat?: boolean; readonly faces?: readonly Numbers[] }
const { abs, atan2, ceil, log2, max, min, tan, PI } = Math, { cross, dot, plus, times, unit } = vectors;
const quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]], few = 16, most = 4;

const reachAlong = (way: Vector3, reach: Numbers) => abs(way[0]) * reach[0] + abs(way[1]) * reach[1] + abs(way[2]) * reach[2];
const along = ([a, b, c]: Vector3, points: Numbers, i: number) => a * points[i] + b * points[i + 1] + c * points[i + 2];
const facesOf = ({ middle, reach }: Room) => quads.map(quad => quad.flatMap(i => middle.map((n, k) => n + (i >> k & 1 ? reach[k] : -reach[k]))));

function lidOf(rim: Numbers, way: Vector3) {
  const side = unit(cross(way, abs(way[0]) < 0.9 * Math.hypot(...way) ? [1, 0, 0] : [0, 1, 0])) ?? [1, 0, 0], other = cross(way, side), middle = [0, 0, 0], points: [angle: number, i: number][] = [];
  for (let i = 0; i < rim.length; i++) middle[i % 3] += 3 * rim[i] / rim.length;
  const right = dot(middle, side), up = dot(middle, other);
  for (let i = 0; i < rim.length; i += 3) points.push([atan2(along(other, rim, i) - up, along(side, rim, i) - right), i]);
  return points.sort(([a], [b]) => a - b).flatMap(([, i]) => [rim[i], rim[i + 1], rim[i + 2]]);
}

function cutFaces(faces: readonly Numbers[], { way, at }: Plane) {
  const kept: Numbers[] = [], rim: number[] = [];
  for (const face of faces) {
    const left: number[] = [];
    let from = face.length - 3, a = along(way, face, from) - at;
    for (let i = 0; i < face.length; i += 3) {
      const b = along(way, face, i) - at;
      if (a >= 0 !== b >= 0) {
        const share = a / (a - b);
        for (let k = 0; k < 3; k++) left.push(face[from + k] + (face[i + k] - face[from + k]) * share);
        if (a >= 0) rim.push(...left.slice(-3));
      }
      if (b >= 0) left.push(face[i], face[i + 1], face[i + 2]);
      from = i;
      a = b;
    }
    if (left.length > 6) kept.push(left);
  }
  if (rim.length > 6) kept.push(lidOf(rim, way));
  return kept;
}

function cut(room: Room, planes: readonly Plane[]): Room | null {
  let { faces } = room;
  for (const plane of planes) {
    const height = dot(plane.way, room.middle) - plane.at, spread = reachAlong(plane.way, room.reach);
    if (height < -spread) return null;
    if (height > spread) continue;
    faces = cutFaces(faces ?? facesOf(room), plane);
    if (!faces.length) return null;
  }
  return faces === room.faces ? room : { ...room, faces };
}

function spanAlong(way: Vector3, { middle, reach, faces }: Room): Span {
  if (!faces) {
    const height = dot(way, middle), spread = reachAlong(way, reach);
    return [height - spread, height + spread];
  }
  let low = Infinity, high = -Infinity;
  for (const face of faces) for (let i = 0; i < face.length; i += 3) {
    const height = along(way, face, i);
    low = min(low, height);
    high = max(high, height);
  }
  return [low, high];
}

function widen(span: Span, n: number) {
  if (n < span[0]) span[0] = n;
  if (n > span[1]) span[1] = n;
}

function slices(rooms: readonly Room[], ends: Numbers, forward: Vector3, sides: readonly [Vector3, Vector3]) {
  const fits = ends.slice(1).map((): readonly [Span, Span] => [[Infinity, -Infinity], [Infinity, -Infinity]]), [right, up] = sides, faces: Numbers[] = [];
  for (const room of rooms) {
    const [low, high] = spanAlong(forward, room), whole = fits.find((_, k) => low >= ends[k] && high <= ends[k + 1]);
    if (whole) whole.forEach((span, k) => spanAlong(sides[k], room).forEach(n => widen(span, n)));
    else faces.push(...room.faces ?? facesOf(room));
  }
  for (const face of faces) {
    const from = face.length - 3;
    let a = along(forward, face, from), x = along(right, face, from), y = along(up, face, from);
    for (let i = 0; i < face.length; i += 3) {
      const b = along(forward, face, i), u = along(right, face, i), v = along(up, face, i);
      for (let k = 0; k < fits.length; k++) {
        if (max(a, b) < ends[k] || min(a, b) > ends[k + 1]) continue;
        for (const end of [a, b]) {
          const share = a === b ? Number(end === b) : (max(ends[k], min(ends[k + 1], end)) - a) / (b - a);
          widen(fits[k][0], x + (u - x) * share);
          widen(fits[k][1], y + (v - y) * share);
        }
      }
      a = b, x = u, y = v;
    }
  }
  return fits;
}

const none: Span = [Infinity, -Infinity], join = ([a, b]: Span, [c, d]: Span): Span => [min(a, c), max(b, d)];
const wholeSpan = (way: Vector3, rooms: readonly Room[]) => rooms.reduce((span, room) => join(span, spanAlong(way, room)), none);
const between = (way: Vector3, [low, high]: Span): Plane[] => [{ way, at: low }, { way: times(way, -1), at: -high }];

function sightPlanes({ right, up, forward, angle, height, frame, near, far, shift: [x, y] }: View) {
  const half = angle ? tan(angle * PI / 360) : height / 2, wide = half * frame[0] / frame[1];
  const sides: readonly (readonly [Vector3, number])[] = [[right, wide * (1 - 2 * x)], [times(right, -1), wide * (1 + 2 * x)], [up, half * (1 - 2 * y)], [times(up, -1), half * (1 + 2 * y)]];
  return [...between(forward, [near, far]), ...sides.map(([way, half]) => angle ? { way: plus(times(forward, half), way), at: 0 } : { way, at: -half })];
}

export function fitShadows(rooms: readonly Room[], camera: View, { right, up, forward }: Pick<View, "right" | "up" | "forward">, soft: number) {
  const deep = wholeSpan(forward, rooms), blur = soft * (deep[1] - deep[0]), sight = sightPlanes(camera);
  const flats = rooms.filter(room => room.flat), alone = flats.length <= few ? flats : [];
  const seen = rooms.map(room => {
    if (!alone.includes(room)) return cut(room, sight);
    const others = rooms.filter(other => other !== room);
    return others.length ? cut(room, [...sight, ...[right, up].flatMap(way => {
      const [low, high] = wholeSpan(way, others);
      return between(way, [low - blur, high + blur]);
    })]) : null;
  }).filter(room => room !== null);
  if (!seen.length) return { deep, blur, fits: [] };
  const [near, far] = wholeSpan(camera.forward, seen), count = camera.angle ? min(most, max(1, ceil(log2(far / near)))) : 1;
  const ends = Array.from({ length: count + 1 }, (_, k) => count > 1 ? near * (far / near) ** (k / count) : k ? Infinity : -Infinity);
  return { deep, blur, fits: slices(seen, ends, camera.forward, [right, up]).filter(([[low, high]]) => low <= high) };
}
