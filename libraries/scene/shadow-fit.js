import { vectors } from "@gemma/core";

const { abs, atan2, ceil, log2, max, min, tan, PI } = Math, { cross, dot, minus, mix, plus, times, unit } = vectors;
const quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]], few = 16, most = 4;

const reachAlong = (way, reach) => abs(way[0]) * reach[0] + abs(way[1]) * reach[1] + abs(way[2]) * reach[2];
const facesOf = ({ middle, reach }) => {
  const corners = Array.from({ length: 8 }, (_, i) => middle.map((n, k) => n + (i >> k & 1 ? reach[k] : -reach[k])));
  return quads.map(quad => quad.map(i => corners[i]));
};

function lidOf(rim, way) {
  const side = unit(cross(way, abs(way[0]) < 0.9 * Math.hypot(...way) ? [1, 0, 0] : [0, 1, 0])), other = cross(way, side);
  const middle = times(rim.reduce((sum, p) => plus(sum, p)), 1 / rim.length);
  const turn = p => atan2(dot(minus(p, middle), other), dot(minus(p, middle), side));
  return rim.map(p => [turn(p), p]).sort(([a], [b]) => a - b).map(([, p]) => p);
}

function cutFaces(faces, { way, at }) {
  const kept = [], rim = [];
  for (const face of faces) {
    const heights = face.map(p => dot(way, p) - at), left = [];
    face.forEach((p, i) => {
      const next = (i + 1) % face.length, a = heights[i], b = heights[next];
      if (a >= 0) left.push(p);
      if (a >= 0 === b >= 0) return;
      const crossing = mix(p, face[next], a / (a - b));
      left.push(crossing);
      rim.push(crossing);
    });
    if (left.length > 2) kept.push(left);
  }
  if (rim.length > 2) kept.push(lidOf(rim, way));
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
  return { ...room, faces };
}

function spanAlong(way, { middle, reach, faces }) {
  if (faces) {
    const heights = faces.flat().map(p => dot(way, p));
    return [min(...heights), max(...heights)];
  }
  const height = dot(way, middle), spread = reachAlong(way, reach);
  return [height - spread, height + spread];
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
  const fits = [];
  for (let i = 0; i < count; i++) {
    const planes = count > 1 ? between(camera.forward, [i, i + 1].map(k => near * (far / near) ** (k / count))) : [];
    const parts = seen.map(room => cut(room, planes)).filter(Boolean);
    if (parts.length) fits.push([wholeSpan(right, parts), wholeSpan(up, parts)]);
  }
  return { deep, blur, fits };
}
