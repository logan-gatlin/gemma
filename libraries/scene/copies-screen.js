import { gp, instruments, readBuffer, transforms, ui } from "@gemma/core";
import { checks, picture } from "@gemma/graphics/board.js";
import { anchorOf, boxOf, isMesh, painter, poseOf, shareOf } from "./copies.js";
import { dots } from "./rows.js";

const { abs, ceil, cos, floor, hypot, log10, log2, max, min, PI, round, sin, sqrt } = Math;
export const width = 264, height = 190;
const middle = [width / 2, height / 2], rim = 14;
const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const minus = (a, b) => [a[0] - b[0], a[1] - b[1], a[2] - b[2]];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const xyz = [0, 1, 2];

export const home = [32, 24];
export function look({ start, dx, dy }) {
  if (!dx && !dy) return {};
  const pace = 0.6, around = start.view[0] - dx * width * pace, above = max(-90, min(90, start.view[1] + dy * height * pace));
  const next = [((around + 180) % 360 + 360) % 360 - 180, above];
  return { view: next.every((n, i) => abs(n - home[i]) < 4) ? home : next.map(n => round(10 * n) / 10) };
}
function sight([around, above]) {
  const [a, b] = [around, above].map(n => n * PI / 180), right = [cos(a), 0, -sin(a)];
  const toward = [sin(a) * cos(b), sin(b), cos(a) * cos(b)];
  return { right, toward, up: cross(toward, right), above: b };
}
const front = sight([0, 0]);

function stepsOf(shares) {
  const far = n => n > 1.25 ? 2 ** ceil(log2(n)) : 1, high = far(max(...shares)), low = 1 - far(1 - min(...shares));
  return Array.from({ length: 13 }, (_, i) => low + (high - low) * i / 12);
}
function fit(values, places, config, eye, wired) {
  const { original, amount } = values, box = boxOf(original), anchor = anchorOf(original, config.held);
  if (!box || !places.length) return { center: [0, 0, 0], half: [0, 0, 0], scale: 1 };
  const corners = Array.from({ length: 8 }, (_, i) => xyz.map(axis => box[i >> axis & 1][axis] - anchor[axis]));
  const known = extents.get(places) ?? {}, shares = () => [amount].flat().map(n => shareOf(n, config));
  extents.set(places, known);
  const frame = (name, steps) => frameOf(known[name] ??= extentOf(values, places, corners, steps()), eye);
  const all = frame("all", () => stepsOf(shares())), near = !wired && frame("near", shares);
  return near.scale > 3 * all.scale ? near : all;
}
const extents = new WeakMap();
function extentOf(values, places, corners, steps) {
  const span = points => xyz.map(axis => points.reduce(([low, high], p) => [min(low, p[axis]), max(high, p[axis])], [Infinity, -Infinity]));
  const reach = span(steps.flatMap(share => corners.map(corner => transforms.point(poseOf(values, share), corner))));
  const core = reach.map(([low, high]) => (low + high) / 2), size = reach.map(([low, high]) => (high - low) / 2);
  const extent = xyz.map(axis => {
    let low = Infinity, high = -Infinity;
    for (const { at: { x, y, z, origin } } of places) {
      const [a, b, c] = [x[axis], y[axis], z[axis]], mid = a * core[0] + b * core[1] + c * core[2] + origin[axis];
      const far = abs(a) * size[0] + abs(b) * size[1] + abs(c) * size[2];
      low = min(low, mid - far), high = max(high, mid + far);
    }
    return [low, high];
  });
  return { center: extent.map(([low, high]) => (low + high) / 2), half: extent.map(([low, high]) => (high - low) / 2) };
}
function frameOf({ center, half }, eye) {
  const across = eye === front ? half[0] : hypot(half[0], half[2]);
  const tall = eye === front ? half[1] : across * abs(sin(eye.above)) + half[1] * cos(eye.above);
  const scale = min((middle[0] - rim) / across, (middle[1] - rim) / tall);
  return { center, half, scale: Number.isFinite(scale) ? scale : 1 };
}

const at = ([x, y]) => x.toFixed(2) + " " + y.toFixed(2);
const around = points => "M" + points.map(at).join("L") + "Z";
const ladder = most => {
  const power = 10 ** floor(log10(most));
  return [5, 2, 1].map(n => n * power).find(n => n <= most * (1 + 1e-9));
};

const mostSides = 40;
function sidesOf(position, [low, high]) {
  const reach = max(...minus(high, low)) || 1, planes = new Map();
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

const hex = ([r, g, b, a = 1], light = 1) => "#" + [r * light, g * light, b * light, a]
  .map(n => round(255 * max(0, min(1, n))).toString(16).padStart(2, "0")).join("");
const beam = ["#ff7a66", "#5fdc92", "#6fb4ff"], light = [-0.4, 0.75, 0.53];
const mostParts = 3600, mostBodies = 1200;

function farFirst(places, toward) {
  const first = places[0]?.at.origin;
  const wide = xyz.map(axis => places.some(({ at: { origin } }) => abs(origin[axis] - first[axis]) > 1e-9 * (1 + abs(first[axis]))));
  const depth = ({ transform: { origin } }) => xyz.reduce((sum, axis) => sum + (wide[axis] ? origin[axis] * toward[axis] : 0), 0);
  return places.map(place => ({ place, depth: depth(place) })).sort((a, b) => a.depth - b.depth).map(({ place }) => place);
}

function normals({ x, y, z }) {
  const [a, b, c] = [cross(y, z), cross(z, x), cross(x, y)], sign = dot(x, a) < 0 ? -1 : 1;
  return ([u, v, w]) => {
    const out = [a[0] * u + b[0] * v + c[0] * w, a[1] * u + b[1] * v + c[1] * w, a[2] * u + b[2] * v + c[2] * w];
    const length = sign * hypot(out[0], out[1], out[2]);
    return length ? [out[0] / length, out[1] / length, out[2] / length] : [0, 0, 0];
  };
}

function paintMesh({ draw, path }, { original, color }, places, frame, eye) {
  const { center, half, scale } = frame, { right, up, toward } = eye;
  const turn = v => [scale * dot(v, right), -scale * dot(v, up)];
  const px = p => { const [x, y] = turn(minus(p, center)); return [middle[0] + x, middle[1] + y]; };

  const step = ladder(26 / scale), [[x0, x1], [z0, z1]] = [0, 2].map(axis => [center[axis] - half[axis], center[axis] + half[axis]]);
  const lines = (from, to) => [from, ...Array.from({ length: max(0, ceil(to / step) - floor(from / step) - 1) }, (_, i) => (floor(from / step) + 1 + i) * step), to];
  path([...lines(x0, x1).map(x => [[x, 0, z0], [x, 0, z1]]), ...lines(z0, z1).map(z => [[x0, 0, z], [x1, 0, z]])]
    .map(([a, b]) => "M" + at(px(a)) + "L" + at(px(b))).join(""), "#3a5a58", 0.8);

  if (!original.vertices) return;
  const paintOf = painter(original, color);
  if (places.length > mostBodies) {
    const [a, b, c] = anchorOf(original, "Middle");
    return crowd(draw, places.map(place => {
      const { x, y, z, origin } = place.transform;
      return { at: px(xyz.map(i => x[i] * a + y[i] * b + z[i] * c + origin[i])), paint: paintOf(place, 0) };
    }));
  }
  const { sides, closed, shell } = bodyOf(original), solid = sides && places.length * sides.length <= mostParts * (closed ? 2 : 1);
  for (const place of farFirst(places, toward)) {
    const t = place.transform, [x, y, z] = [t.x, t.y, t.z].map(turn), [ox, oy] = px(t.origin);
    const put = p => [ox + p[0] * x[0] + p[1] * y[0] + p[2] * z[0], oy + p[0] * x[1] + p[1] * y[1] + p[2] * z[1]];
    if (!solid) {
      const paint = paintOf(place, 0);
      if (paint[3]) shadeBall(draw, hull(shell.map(put)), paint, paint[3] < 1 ? 1 : min(7, floor(mostParts / places.length)));
      continue;
    }
    const shown = [], outward = normals(t);
    for (const { normal, vertex, loops } of sides) {
      const out = outward(normal), facing = dot(out, toward), paint = paintOf(place, vertex);
      if (!paint[3] || closed && facing <= 0 && paint[3] === 1) continue;
      const glow = light[0] * dot(out, right) + light[1] * dot(out, up) + light[2] * facing;
      let d = "";
      for (const loop of loops) {
        for (let i = 0; i < loop.length; i++) d += (i ? "L" : "M") + at(put(loop[i]));
        d += "Z";
      }
      shown.push({ facing, d, fill: hex(paint, max(0.2, 0.4 + 0.6 * abs(glow)) * (facing < 0 ? 0.6 : 1)) });
    }
    for (const { d, fill } of shown.sort((a, b) => a.facing - b.facing)) draw.path(d, { fill, stroke: "#0c1517b0", strokeWidth: 0.7 });
  }
}

function shadeBall(draw, points, paint, steps) {
  const mean = [0, 1].map(axis => points.reduce((sum, p) => sum + p[axis], 0) / points.length);
  const lit = points.reduce((best, p) => p[0] * light[0] - p[1] * light[1] > best[0] * light[0] - best[1] * light[1] ? p : best);
  const spot = mean.map((n, axis) => n + 0.55 * (lit[axis] - n));
  for (let i = 0; i < steps; i++) {
    const share = i / steps, outline = around(points.map(p => p.map((n, axis) => n + (spot[axis] - n) * share * 0.95)));
    draw.path(outline, { fill: hex(paint, steps > 1 ? 0.42 + 0.58 * (i + 1) / steps : 0.8), ...(i ? {} : { stroke: "#0c1517b0", strokeWidth: 0.7 }) });
  }
}

function crowd(draw, copies) {
  const groups = new Map();
  for (const { at, paint } of copies) {
    if (!paint[3] || !at.every((n, axis) => n > 2 && n < 2 * middle[axis] - 2)) continue;
    const steps = paint.map(n => round(8 * max(0, min(1, n)))), key = steps.reduce((sum, n) => 16 * sum + n, 0);
    if (!groups.has(key)) groups.set(key, { fill: hex(steps.map(n => n / 8)), places: [] });
    groups.get(key).places.push(at);
  }
  for (const { fill, places } of groups.values()) dots(draw, places, 2, fill);
}

export function screen(values, { places, fault }, config, copies, wired, preview) {
  const { original } = values, flat = !!original && !isMesh(original), ready = !!places;
  const eye = flat ? front : sight(config.view), frame = ready && fit(values, places, config, eye, wired);
  const layer = paint => instruments.face(width, height, paint).absolute().inset(0);
  const back = layer(p => {
    if (!flat) return p.well(0, 0, width, height);
    p.opening(0, 0, width, height);
    checks(p, 1, 1, width - 2, height - 2, 10);
  });
  const over = layer(p => {
    const { path, text, draw, line } = p, print = flat ? instruments.ink : instruments.low;
    if (ready && !flat) paintMesh(p, values, places, frame, eye);
    if (preview && ready) {
      draw.rect(10, 9, 61, 17, { radius: 2, fill: instruments.glass, stroke: "#688680" });
      text(40, 21, "PREVIEW", instruments.low, 10);
    }
    if (flat) p.lip(0, 0, width, height, { ends: 5 });
    if (!ready) return text(...middle.map((n, i) => n + 5 * i), fault, print, 14, "middle", width - 24);
    if (!places.length) return text(middle[0], middle[1] + 5, "No copies", print, 14);
    const bar = ladder(46 / frame.scale), length = bar * frame.scale;
    path(`M12 ${height - 16}v5h${length.toFixed(2)}v-5`, print, 1.4);
    text(12, height - 21, instruments.formatNumber("default", bar, { compact: true }).text, print, 11, "start");
    if (!flat) for (const axis of xyz)
      line(width - 26, height - 24, width - 26 + 15 * eye.right[axis], height - 24 - 15 * eye.up[axis], beam[axis], 2);
  });
  const root = gp.div().sizeFull().relative().child(back);
  if (ready && flat && copies) root.child(picture([copies], { width, height }, { scale: frame.scale, center: frame.center }));
  root.child(over);
  if (!flat) root.cursor("grab").onDrag(ui.action("look"));
  return ui.fixed(width, height, root);
}
