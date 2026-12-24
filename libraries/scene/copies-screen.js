import { gp, instruments, readBuffer, ui, vectors } from "@gemma/core";
import { checks, picture, proof } from "@gemma/graphics/board.js";
import { anchorOf, boxOf, facing, isMesh, painter } from "./copies.js";
import { light, orbit, scaleBar, turned } from "./orbit.js";
import { dots } from "./rows.js";

const { abs, ceil, cos, floor, hypot, max, min, round, sin, sqrt } = Math, { cross, dot, minus, unit } = vectors;
export const width = 320, height = 276;
const middle = [width / 2, height / 2], rim = 14, xyz = [0, 1, 2], front = orbit([0, 0]);
export const lookAround = drag => turned(drag, [width, height]);

export const boxAround = points => xyz.map(axis => points.reduce(([low, high], p) => [min(low, p[axis]), max(high, p[axis])], [Infinity, -Infinity]));
export function extentOf(box, ways) {
  if (!box) return null;
  const core = box.map(([low, high]) => (low + high) / 2), size = box.map(([low, high]) => (high - low) / 2);
  return xyz.map(axis => {
    let low = Infinity, high = -Infinity;
    for (const { x, y, z, origin } of ways) {
      const [a, b, c] = [x[axis], y[axis], z[axis]], mid = a * core[0] + b * core[1] + c * core[2] + origin[axis];
      const far = abs(a) * size[0] + abs(b) * size[1] + abs(c) * size[2];
      low = min(low, mid - far), high = max(high, mid + far);
    }
    return [low, high];
  });
}
function frameOf(extent, eye) {
  if (!extent?.every(([low]) => low < Infinity)) return { center: [0, 0, 0], half: [0, 0, 0], scale: 1 };
  const center = extent.map(([low, high]) => (low + high) / 2), half = extent.map(([low, high]) => (high - low) / 2);
  const across = eye === front ? half[0] : hypot(half[0], half[2]), tall = across * abs(eye.toward[1]) + half[1] * eye.up[1];
  const scale = min((middle[0] - rim) / across, (middle[1] - rim) / tall);
  return { center, half, scale: Number.isFinite(scale) ? scale : 1 };
}

const mostSides = 40;
function sidesOf(position, box) {
  const low = box.map(([low]) => low), reach = max(...box.map(([low, high]) => high - low)) || 1, planes = new Map();
  const cell = i => xyz.reduce((sum, axis) => sum * 65536 + round((position[i + axis] - low[axis]) / reach * 60000), 0);
  for (let i = 0; i + 8 < position.length; i += 9) {
    const [a, b, c] = [i, i + 3, i + 6].map(k => [position[k], position[k + 1], position[k + 2]]);
    const normal = cross(minus(b, a), minus(c, a)), area = hypot(...normal);
    if (!area) continue;
    const out = normal.map(n => n / area), key = [...out, dot(out, minus(a, low)) / reach].reduce((sum, n) => sum * 4096 + round((n + 2) * 1000), 0);
    if (!planes.has(key)) {
      if (planes.size === mostSides) return null;
      planes.set(key, { normal: out, vertex: i / 3, edges: new Map() });
    }
    const { edges } = planes.get(key), ends = [i, i + 3, i + 6];
    const names = ends.map(cell);
    names.forEach((name, k) => {
      const next = names[(k + 1) % 3], back = edges.get(next)?.findIndex(edge => edge.to === name) ?? -1;
      if (back >= 0) return edges.get(next).splice(back, 1);
      if (!edges.has(name)) edges.set(name, []);
      edges.get(name).push({ to: next, point: ends[k] });
    });
  }
  const rims = new Set([...planes.values()].flatMap(({ edges }) => [...edges].flatMap(([from, list]) => list.map(({ to }) => from + " " + to))));
  const closed = [...rims].every(edge => rims.has(edge.split(" ").reverse().join(" ")));
  const sides = [...planes.values()].map(({ normal, vertex, edges }) => {
    const loops = [];
    for (const [first] of edges) while (edges.get(first).length) {
      const loop = [];
      for (let next = first, edge; edge = edges.get(next)?.pop(); next = edge.to) loop.push(edge.point);
      loops.push(loop.map(i => [position[i], position[i + 1], position[i + 2]]));
    }
    return { normal, vertex, loops };
  });
  return { sides, closed };
}

const directions = Array.from({ length: 240 }, (_, i) => {
  const y = 1 - (2 * i + 1) / 240, r = sqrt(1 - y * y), a = i * 2.39996;
  return [r * cos(a), y, r * sin(a)];
});
function shellOf(position) {
  const step = 3 * ceil(position.length / 36_000), found = new Set();
  for (const [x, y, z] of directions) {
    let best = -Infinity, far = 0;
    for (let i = 0; i < position.length; i += step) {
      const n = x * position[i] + y * position[i + 1] + z * position[i + 2];
      if (n > best) best = n, far = i;
    }
    found.add(far);
  }
  return [...found].map(i => [position[i], position[i + 1], position[i + 2]]);
}
function hull(points) {
  points = [...points].sort((a, b) => a[0] - b[0] || a[1] - b[1]);
  const half = list => list.reduce((line, p) => {
    for (let n = line.length; n > 1; n--) {
      const [a, b] = [line[n - 2], line[n - 1]];
      if ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) > 0) break;
      line.pop();
    }
    return [...line, p];
  }, []);
  return [...half(points).slice(0, -1), ...half(points.reverse()).slice(0, -1)];
}

const bodies = new WeakMap();
function bodyOf(original) {
  if (bodies.has(original)) return bodies.get(original);
  const position = readBuffer(original, "position"), body = { ...sidesOf(position, boxOf(original)), shell: shellOf(position) };
  bodies.set(original, body);
  return body;
}

const lit = ([r, g, b, a = 1], share) => gp.hex([r * share, g * share, b * share, a]);
const mostParts = 3600, mostBodies = 1200, least = 3;

function farFirst(places, toward) {
  const first = places[0]?.at, wide = xyz.map(axis => places.some(({ at }) => abs(at[axis] - first[axis]) > 1e-9 * (1 + abs(first[axis]))));
  const depth = ({ at }) => xyz.reduce((sum, axis) => sum + (wide[axis] ? at[axis] * toward[axis] : 0), 0);
  return places.map(place => ({ place, depth: depth(place) })).sort((a, b) => a.depth - b.depth).map(({ place }) => place);
}

function normals(transform) {
  const { normal: [a, b, c] } = facing(transform);
  return ([u, v, w]) => unit(xyz.map(axis => a[axis] * u + b[axis] * v + c[axis] * w)) ?? [0, 0, 0];
}

function paintMesh({ draw, path }, original, places, frame, eye) {
  const { center, half, scale } = frame, { right, up, toward } = eye;
  const flat = v => [scale * dot(v, right), -scale * dot(v, up)];
  const px = p => { const [x, y] = flat(minus(p, center)); return [middle[0] + x, middle[1] + y]; };

  const step = gp.roundUp(12 / scale), [[x0, x1], [z0, z1]] = [0, 2].map(axis => [center[axis] - half[axis], center[axis] + half[axis]]);
  const lines = (from, to) => [from, ...Array.from({ length: max(0, ceil(to / step) - floor(from / step) - 1) }, (_, i) => (floor(from / step) + 1 + i) * step), to];
  path([...lines(x0, x1).map(x => [[x, 0, z0], [x, 0, z1]]), ...lines(z0, z1).map(z => [[x0, 0, z], [x1, 0, z]])]
    .map(line => gp.trail(line.map(px))).join(""), "#3a5a58", 0.8);

  if (!original.vertices) return;
  const paintOf = painter(original), wide = scale * hypot(...boxOf(original).map(([low, high]) => high - low));
  const { specks = [], bodies = [] } = Object.groupBy(places, ({ transform: { x, y, z } }) => {
    const size = wide * sqrt(max(dot(x, x), dot(y, y), dot(z, z)));
    return !size ? "gone" : size < least || places.length > mostBodies ? "specks" : "bodies";
  });
  const [a, b, c] = anchorOf(original, "Middle");
  crowd(draw, specks.map(place => {
    const { x, y, z, origin } = place.transform;
    return { at: px(xyz.map(i => x[i] * a + y[i] * b + z[i] * c + origin[i])), paint: paintOf(place, 0) };
  }));
  if (!bodies.length) return;
  const { sides, closed, shell } = bodyOf(original), solid = sides && bodies.length * sides.length <= mostParts * (closed ? 2 : 1);
  for (const place of farFirst(bodies, toward)) {
    const t = place.transform, [x, y, z] = [t.x, t.y, t.z].map(flat), [ox, oy] = px(t.origin);
    const put = p => [ox + p[0] * x[0] + p[1] * y[0] + p[2] * z[0], oy + p[0] * x[1] + p[1] * y[1] + p[2] * z[1]];
    if (!solid) {
      const paint = paintOf(place, 0);
      if (paint[3]) shadeBall(draw, hull(shell.map(put)), paint, paint[3] < 1 ? 1 : min(7, floor(mostParts / bodies.length)));
      continue;
    }
    const shown = [], outward = normals(t);
    for (const { normal, vertex, loops } of sides) {
      const out = outward(normal), near = dot(out, toward), paint = paintOf(place, vertex);
      if (!paint[3] || closed && near <= 0 && paint[3] === 1) continue;
      const d = loops.map(loop => gp.trail(loop.map(put), true)).join("");
      shown.push({ near, d, fill: lit(paint, max(0.2, 0.4 + 0.6 * abs(dot(eye.look(out), light))) * (near < 0 ? 0.6 : 1)) });
    }
    for (const { d, fill } of shown.sort((a, b) => a.near - b.near)) draw.path(d, { fill, ...(bodies.length < 400 && { stroke: "#0c1517b0", strokeWidth: 0.7 }) });
  }
}

function shadeBall(draw, points, paint, steps) {
  const mean = [0, 1].map(axis => points.reduce((sum, p) => sum + p[axis], 0) / points.length);
  const near = points.reduce((best, p) => p[0] * light[0] - p[1] * light[1] > best[0] * light[0] - best[1] * light[1] ? p : best);
  const spot = mean.map((n, axis) => n + 0.55 * (near[axis] - n));
  for (let i = 0; i < steps; i++) {
    const share = i / steps, outline = gp.trail(points.map(p => p.map((n, axis) => n + (spot[axis] - n) * share * 0.95)), true);
    draw.path(outline, { fill: lit(paint, steps > 1 ? 0.42 + 0.58 * (i + 1) / steps : 0.8), ...(i ? {} : { stroke: "#0c1517b0", strokeWidth: 0.7 }) });
  }
}

function crowd(draw, copies) {
  const groups = new Map();
  for (const { at, paint } of copies) {
    if (!paint[3] || !at.every((n, axis) => n > 2 && n < 2 * middle[axis] - 2)) continue;
    const steps = paint.map(n => round(8 * max(0, min(1, n)))), key = steps.reduce((sum, n) => 16 * sum + n, 0);
    if (!groups.has(key)) groups.set(key, { fill: gp.hex(steps.map(n => n / 8)), places: [] });
    groups.get(key).places.push(at);
  }
  for (const { fill, places } of groups.values()) dots(draw, places, copies.length > 400 ? 2 : 3, fill);
}

export function screen({ original, places, extent, fault, view, copies, preview }) {
  const flat = !!original && !isMesh(original), ready = !!places;
  const eye = flat ? front : orbit(view), frame = ready && frameOf(extent, eye);
  const layer = paint => instruments.face(width, height, paint).absolute().inset(0);
  const back = layer(p => {
    if (!flat) return p.well(0, 0, width, height);
    p.opening(0, 0, width, height);
    checks(p, 1, 1, width - 2, height - 2, 10);
  });
  const over = layer(p => {
    const { line } = p, print = flat ? instruments.ink : instruments.low;
    if (ready && !flat) paintMesh(p, original, places, frame, eye);
    if (preview) proof(p, instruments.glass);
    if (flat) p.lip(0, 0, width, height, { ends: 5 });
    const note = !ready ? fault : !places.length && "Empty";
    if (note) return p.note(note, flat ? { color: print } : {});
    scaleBar(p, [12, height - 16], frame.scale, { color: print });
    if (!flat) for (const axis of xyz)
      line(width - 26, height - 24, width - 26 + 15 * eye.right[axis], height - 24 - 15 * eye.up[axis], instruments.axisGlow[axis], 2);
  });
  const root = gp.div().sizeFull().relative().child(back);
  if (ready && flat && copies) root.child(picture([copies], { width, height }, { scale: frame.scale, center: frame.center }));
  root.child(over);
  if (!flat) root.cursor("grab").onDrag(ui.action("look"));
  return ui.fixed(width, height, root);
}
