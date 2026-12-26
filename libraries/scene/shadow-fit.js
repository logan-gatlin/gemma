import { vectors } from "@gemma/core";

const { abs, atan2, ceil, log2, max, min, tan, PI } = Math, { cross, dot, plus, times, unit } = vectors;
const quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]], few = 16, most = 4;

const reachAlong = (way, reach) => abs(way[0]) * reach[0] + abs(way[1]) * reach[1] + abs(way[2]) * reach[2];
const along = ([a, b, c], points, i) => a * points[i] + b * points[i + 1] + c * points[i + 2];
const facesOf = ({ middle, reach }) => quads.map(quad => quad.flatMap(i => middle.map((n, k) => n + (i >> k & 1 ? reach[k] : -reach[k]))));

function lidOf(rim, way) {
  const side = unit(cross(way, abs(way[0]) < 0.9 * Math.hypot(...way) ? [1, 0, 0] : [0, 1, 0])), other = cross(way, side), middle = [0, 0, 0], points = [];
  for (let i = 0; i < rim.length; i++) middle[i % 3] += 3 * rim[i] / rim.length;
  const right = dot(middle, side), up = dot(middle, other);
  for (let i = 0; i < rim.length; i += 3) points.push([atan2(along(other, rim, i) - up, along(side, rim, i) - right), i]);
  return points.sort(([a], [b]) => a - b).flatMap(([, i]) => [rim[i], rim[i + 1], rim[i + 2]]);
}

function cutFaces(faces, { way, at }) {
  const kept = [], rim = [];
  for (const face of faces) {
    const left = [];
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

function cut(room, planes) {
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

function spanAlong(way, { middle, reach, faces }) {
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

function widen(span, n) {
  if (n < span[0]) span[0] = n;
  if (n > span[1]) span[1] = n;
}

function slices(rooms, ends, forward, sides) {
  const fits = ends.slice(1).map(() => sides.map(() => [Infinity, -Infinity])), [right, up] = sides, faces = [];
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

const none = [Infinity, -Infinity], join = ([a, b], [c, d]) => [min(a, c), max(b, d)];
const wholeSpan = (way, rooms) => rooms.reduce((span, room) => join(span, spanAlong(way, room)), none);
const between = (way, [low, high]) => [{ way, at: low }, { way: times(way, -1), at: -high }];

function sightPlanes({ right, up, forward, angle, height, frame, near, far }) {
  const half = angle ? tan(angle * PI / 360) : height / 2, wide = half * frame[0] / frame[1];
  const sides = [[right, wide], [times(right, -1), wide], [up, half], [times(up, -1), half]];
  return [...between(forward, [near, far]), ...sides.map(([way, half]) => angle ? { way: plus(times(forward, half), way), at: 0 } : { way, at: -half })];
}

export function fitShadows(rooms, camera, { right, up, forward }, soft) {
  const deep = wholeSpan(forward, rooms), blur = soft * (deep[1] - deep[0]), sight = sightPlanes(camera);
  const flats = rooms.filter(room => room.flat), alone = flats.length <= few ? flats : [];
  const seen = rooms.map(room => {
    if (!alone.includes(room)) return cut(room, sight);
    const others = rooms.filter(other => other !== room);
    return others.length ? cut(room, [...sight, ...[right, up].flatMap(way => {
      const [low, high] = wholeSpan(way, others);
      return between(way, [low - blur, high + blur]);
    })]) : null;
  }).filter(Boolean);
  if (!seen.length) return { deep, blur, fits: [] };
  const [near, far] = wholeSpan(camera.forward, seen), count = camera.angle ? min(most, max(1, ceil(log2(far / near)))) : 1;
  const ends = Array.from({ length: count + 1 }, (_, k) => count > 1 ? near * (far / near) ** (k / count) : k ? Infinity : -Infinity);
  return { deep, blur, fits: slices(seen, ends, camera.forward, [right, up]).filter(([[low, high]]) => low <= high) };
}
