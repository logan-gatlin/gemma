import { array, number, struct, transforms, vector } from "@gemma/core";
import { bounds, dash, drawing, outline, transform } from "@gemma/graphics";
import { area, crop, cut, flipped, line, off } from "./clipping.js";
import { surfacePoints } from "./surface.js";

const { abs, floor, hypot, log2, max, min } = Math;

export const Pieces = array(struct({ face: number(), size: vector(2), drawing: drawing() }, "drawing piece"));

export const along = ([a, b, c, d], [x, y]) => [a * x + c * y, b * x + d * y];
export const at = (map, point) => along(map, point).map((n, i) => n + map[4 + i]);
export const chain = (outer, inner) =>
  [...along(outer, inner), ...along(outer, inner.slice(2)), ...at(outer, inner.slice(4))];
export const inverse = ([a, b, c, d, e, f]) => {
  const area = a * d - b * c, turn = [d / area, -b / area, -c / area, a / area];
  return [...turn, ...along(turn, [-e, -f])];
};
export const still = [1, 0, 0, 1, 0, 0];

const between = (a, b, t) => a.map((n, i) => n + (b[i] - n) * t);
export const distance = (a, b) => hypot(b[0] - a[0], b[1] - a[1]);

export const memo = build => {
  const known = new WeakMap();
  return key => {
    if (!known.has(key)) known.set(key, build(key));
    return known.get(key);
  };
};

function glue(a, k, b, e) {
  const from = a[k], to = a[(k + 1) % a.length], start = b[(e + 1) % b.length], end = b[e];
  if (!start || !end) return null;
  const one = distance(from, to), two = distance(start, end);
  if (!(one > 0 && two > 0)) return null;
  const [ux, uy] = between(from, to, 1 / one).map((n, i) => n - from[i]);
  const [vx, vy] = between(start, end, 1 / two).map((n, i) => n - start[i]), grow = two / one;
  const turn = [grow * vx * ux + vy * uy, grow * vy * ux - vx * uy, grow * vx * uy - vy * ux, grow * vy * uy + vx * ux];
  const [x, y] = along(turn, from);
  return [...turn, start[0] - x, start[1] - y];
}

function parts(points, slack) {
  const turn = (a, b, c) => {
    const [[x, y], [x1, y1], [x2, y2]] = [points[a], points[b], points[c]];
    return (x1 - x) * (y2 - y) - (y1 - y) * (x2 - x);
  };
  const left = points.map((_, i) => i), triangles = [], flat = slack ** 2;
  const around = i => [left.at(i - 1), left[i], left[(i + 1) % left.length]];
  if (left.every((_, i) => turn(...around(i)) >= -flat)) return [left];
  const dents = new Set(left.filter((_, i) => turn(...around(i)) <= flat));
  const same = (p, q) => points[p][0] === points[q][0] && points[p][1] === points[q][1];
  while (left.length > 3) {
    const free = (b, i) => {
      if (dents.has(b)) return false;
      const [a, , c] = around(i);
      for (const p of dents)
        if (turn(a, b, p) >= 0 && turn(b, c, p) >= 0 && turn(c, a, p) >= 0 && !same(p, a) && !same(p, b) && !same(p, c)) return false;
      return true;
    };
    const ear = max(0, left.findIndex(free));
    triangles.push(around(ear));
    left.splice(ear, 1);
    for (const i of [ear % left.length, (ear + left.length - 1) % left.length])
      if (turn(...around(i)) > flat) dents.delete(left[i]);
      else dents.add(left[i]);
  }
  return [...triangles, left];
}

export const plan = memo(faces => {
  const largest = faces.reduce((most, { size }) => max(most, ...size), 0) || 1, least = 1e-6 * largest, slack = 1e-9 * largest;
  const sheets = faces.map(({ id, name, size, corners }) => {
    const [w, h] = size.map(n => max(n, least));
    return { id, name, size: [w, h], empty: min(...size) < least, points: corners.map(([u, v]) => [u * w, v * h]) };
  });
  const index = new Map(sheets.map(({ id }, i) => [id, i]));
  const joints = faces.map(({ neighbors }, i) => neighbors.map((next, edge) => {
    const face = next ? index.get(next.face) : undefined;
    const map = face !== undefined && glue(sheets[i].points, edge, sheets[face].points, next.edge);
    return map ? { face, edge: next.edge, map } : null;
  }));
  const cells = sheets.flatMap(({ points }, face) => parts(points, slack).map(corners => ({ face, corners })));
  const sides = new Map(cells.flatMap(({ face, corners }, cell) => corners.map((from, side) =>
    [[face, from, corners[(side + 1) % corners.length]].join(), { cell, side }])));
  return {
    sheets, joints, index, largest, slack,
    own: sheets.map((_, face) => cells.flatMap((cell, i) => cell.face === face ? [i] : [])),
    cells: cells.map(({ face, corners }) => {
      const points = corners.map(i => sheets[face].points[i]), count = sheets[face].points.length;
      const lines = points.map((a, i) => line(a, points[(i + 1) % points.length]));
      const links = corners.map((from, i) => {
        const to = corners[(i + 1) % corners.length];
        if (to !== (from + 1) % count) return { ...sides.get([face, to, from].join()), map: still, inside: true };
        const joint = joints[face][from], n = joint && sheets[joint.face].points.length;
        const beyond = joint && sides.get([joint.face, joint.edge, (joint.edge + 1) % n].join());
        return beyond ? { ...beyond, map: joint.map } : null;
      });
      return { face, points, lines, links, area: area(points) };
    }),
  };
});

const mostSteps = 1000;
function walk({ cells, slack }, { cell, point, turn, lost }, step) {
  let way = along(turn, step);
  if (lost) return { cell, point: point.map((n, i) => n + way[i]), turn, lost };
  const passed = new Map();
  for (let count = 0; count < mostSteps; count++) {
    const { lines, links } = cells[cell], length = hypot(...way);
    if (!length) break;
    let exit = -1, part = 1 - 1e-12, steep = 0;
    lines.forEach((line, i) => {
      const out = line ? -(line[0] * way[0] + line[1] * way[1]) : 0;
      if (out <= 1e-9 * length) return;
      const reached = max(0, off(line, point)) / out, same = abs(reached - part) < 1e-12 && exit >= 0;
      if (same ? out > steep : reached < part) exit = i, part = reached, steep = out;
    });
    if (exit < 0) return { cell, point: point.map((n, i) => n + way[i]), turn };
    const gone = way.map(n => n * part), link = links[exit];
    point = point.map((n, i) => n + gone[i]);
    way = way.map((n, i) => n - gone[i]);
    if (!link) return { cell, point: point.map((n, i) => n + way[i]), turn, lost: true };
    const key = cell + " " + exit, before = passed.get(key), left = hypot(...way), course = way.map(n => n / left);
    if (before && left && before.left > left && distance(before.point, point) < slack && distance(before.course, course) < 1e-9) {
      way = way.map(n => n * (left % (before.left - left)) / left);
      passed.clear();
    } else passed.set(key, { point, left, course });
    ({ cell } = link);
    point = at(link.map, point), way = along(link.map, way);
    turn = [...along(link.map, turn), ...along(link.map, turn.slice(2))];
  }
  return { cell, point, turn };
}

export function nearest({ points, lines, links }, goal, slack = 0) {
  if (lines.every(line => !line || off(line, goal) >= -slack)) return { point: goal, away: 0 };
  let best = { away: Infinity };
  points.forEach((a, i) => {
    if (links[i]?.inside) return;
    const b = points[(i + 1) % points.length], length = distance(a, b);
    const t = length ? ((goal[0] - a[0]) * (b[0] - a[0]) + (goal[1] - a[1]) * (b[1] - a[1])) / length ** 2 : 0;
    const point = between(a, b, max(0, min(1, t))), away = distance(point, goal);
    if (away < best.away - slack) best = { point, away };
  });
  return best;
}

export function locate(faces, { face, u, v }) {
  const surface = plan(faces), { cells, sheets, slack } = surface, home = surface.index.get(face);
  if (home === undefined || !sheets[home].points.length) return null;
  const goal = [u * sheets[home].size[0], v * sheets[home].size[1]];
  let spot, near = Infinity;
  for (const cell of surface.own[home]) {
    const { point, away } = nearest(cells[cell], goal, slack);
    if (away < near - slack) near = away, spot = { cell, point, turn: still.slice(0, 4) };
  }
  if (near) {
    const [x, y] = goal.map((n, i) => n - spot.point[i]);
    spot = walk(surface, walk(surface, spot, [x, 0]), [0, y]);
  }
  const sheet = sheets[cells[spot.cell].face], [s, t] = spot.point.map((n, i) => n / sheet.size[i]);
  const held = n => spot.lost ? n : max(0, min(1, n));
  return { ...spot, lost: !!spot.lost, face: sheet.id, u: held(s), v: held(t) };
}

export function axes({ turn }, angle) {
  const { x, y } = transforms.from({ rotation: angle });
  return [...along(turn, x), ...along(turn, y)];
}

const finder = memo(surfacePoints);
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const unit = v => {
  const length = hypot(...v);
  return length > 0 ? v.map(n => n / length || 0) : null;
};

export function pose(mesh, spot, angle) {
  const found = spot.lost ? null : finder(mesh)(spot.face, spot.u, spot.v);
  if (!found) return null;
  const { position, normal } = found, [right, up] = axes(spot, angle);
  const tangent = found.tangent ?? unit(cross([0, 1, 0], normal)) ?? [1, 0, 0], bitangent = cross(normal, tangent);
  const x = unit(tangent.map((n, i) => n * right + bitangent[i] * up)) ?? tangent;
  return { x, y: cross(normal, x), z: normal, origin: position };
}

const fills = memo(drawing => {
  const known = new Map();
  return fine => {
    if (!known.has(fine)) known.set(fine, drawing.layers.flatMap(({ path, fill, stroke }) => {
      const inside = { contours: path.contours.filter(contour => contour.closed) };
      const covered = stroke?.width > 0 ? outline(dash(path, stroke.dash, stroke.offset), stroke, fine) : { contours: [] };
      return [[inside, fill], [covered, stroke?.paint]].flatMap(([path, fill]) => {
        const box = fill && bounds(path);
        if (!box) return [];
        const [left, bottom, right, top] = box;
        return [{ layer: { path, fill }, box: [[left, bottom], [right, bottom], [right, top], [left, top]] }];
      });
    }));
    return known.get(fine);
  };
});

const mostPatches = 1000;
function patches({ cells, own, largest, slack }, spot, reach) {
  const { face, points, lines } = cells[spot.cell];
  const solid = (shapes, cell) => shapes.map(shape => shape.filter((p, i) => distance(p, shape.at(i - 1)) > slack))
    .filter(shape => shape.length > 2 && area(shape) > 1e-8 * cells[cell].area);
  const middle = [0, 1].map(axis => points.reduce((sum, p) => sum + p[axis] / points.length, 0));
  const trace = 1e-6 * largest, onEdge = !spot.lost && lines.some(line => line && off(line, spot.point) < trace);
  const eye = onEdge ? between(spot.point, middle, min(1, trace / distance(spot.point, middle))) : spot.point;

  const share = (shape, patch, other) => {
    const [a, b] = [patch.eye, other.eye], length = distance(a, b);
    if (length < 1e-3 * trace) return [shape];
    const [x, y] = [(a[0] - b[0]) / length, (a[1] - b[1]) / length];
    const nearer = [x, y, -(x * (a[0] + b[0]) + y * (a[1] + b[1])) / 2], result = [crop(shape, [nearer])];
    let rest = crop(shape, [flipped(nearer)]);
    for (const ray of other.rays) {
      result.push(crop(rest, [flipped(ray)]));
      rest = crop(rest, [ray]);
    }
    return solid(result, patch.cell);
  };

  const found = [], waiting = own[face].map(cell => ({ cell, map: still, eye, rays: [], away: 0, home: true }));
  while (waiting.length && found.length < mostPatches) {
    const next = waiting.reduce((best, { away }, i) => away < waiting[best].away ? i : best, 0);
    const [patch] = waiting.splice(next, 1), { points, lines, links } = cells[patch.cell];
    let shapes = solid([crop(points, patch.rays)], patch.cell);
    for (const other of found) if (other.cell === patch.cell) shapes = shapes.flatMap(shape => share(shape, patch, other));
    if (!shapes.length) continue;
    found.push({ ...patch, shapes });
    links.forEach((link, i) => {
      if (!lines[i] || !link || i === patch.entry || patch.home && link.inside || !(off(lines[i], patch.eye) > 0)) return;
      const from = points[i], to = points[(i + 1) % points.length], length = distance(from, to);
      const seen = shapes.flat().filter(p => abs(off(lines[i], p)) <= slack).map(p => distance(from, p) / length);
      const [low, high] = [min(...seen), max(...seen)];
      if (!(high - low > 1e-9)) return;
      const window = [between(from, to, low), between(from, to, high)], [x, y] = [0, 1].map(k => window[1][k] - window[0][k]);
      const t = ((patch.eye[0] - window[0][0]) * x + (patch.eye[1] - window[0][1]) * y) / (x * x + y * y);
      const away = distance(patch.eye, between(...window, max(0, min(1, t))));
      if (away >= reach) return;
      const [a, b, sight] = [...window, patch.eye].map(p => at(link.map, p));
      waiting.push({
        cell: link.cell, entry: link.side, map: chain(link.map, patch.map), eye: sight, away,
        rays: [line(sight, a), line(b, sight)].filter(Boolean),
      });
    });
  }
  return found.map((patch, i) => ({
    ...patch,
    shapes: found.slice(i + 1).filter(({ cell }) => cell === patch.cell)
      .reduce((shapes, other) => shapes.flatMap(shape => share(shape, patch, other)), patch.shapes),
  }));
}

export function spread(faces, drawings, spot, { angle, scale }) {
  if (!scale) return [];
  const surface = plan(faces), { cells, sheets, largest, slack } = surface;
  const map = [...axes(spot, angle).map(n => n * scale), ...spot.point];
  const fine = 2 ** floor(log2(5e-4 * largest / abs(scale)));
  const layers = drawings.flatMap(drawing => fills(drawing)(fine));
  const reach = max(0, ...layers.flatMap(({ box }) => box.map(corner => distance(at(map, corner), spot.point))));
  if (!reach) return [];
  return patches(surface, spot, reach).flatMap(patch => {
    const { face } = cells[patch.cell], total = chain(patch.map, map);
    if (sheets[face].empty) return [];
    return layers.flatMap(({ layer, box }, order) => {
      const corners = box.map(corner => at(total, corner));
      const near = patch.shapes.filter(shape => shape.every((a, i) => {
        const side = line(a, shape[(i + 1) % shape.length]);
        return !side || corners.some(corner => off(side, corner) > 0);
      }));
      if (!near.length) return [];
      const { path, fill } = transform({ layers: [layer] }, total).layers[0];
      const contours = near.flatMap(shape => cut(path.contours, shape, slack));
      return contours.length ? [{ face, order, fill, contours, map: total }] : [];
    });
  });
}

export function gather(cuts, places) {
  const layers = [];
  for (const { face, order, fill, contours, map } of cuts.toSorted((a, b) => a.order - b.order)) {
    const place = places?.[face], whole = place ? chain(place, map) : map, size = hypot(...whole.slice(0, 4));
    const layer = { path: { contours }, fill }, moved = place ? transform({ layers: [layer] }, place).layers[0] : layer;
    const same = layers.findLast(other => other.order === order &&
      (Array.isArray(fill) || other.whole.every((n, i) => abs(n - whole[i]) <= 1e-6 * (i < 4 ? size : 1 + abs(n)))));
    if (same) same.layer.path.contours.push(...moved.path.contours);
    else layers.push({ order, whole, layer: { ...moved, path: { contours: [...moved.path.contours] } } });
  }
  return layers.map(({ layer }) => layer);
}

export const pieces = (faces, cuts) => faces.flatMap(({ id, size }, face) => {
  const layers = gather(cuts.filter(piece => piece.face === face));
  return layers.length ? [{ face: id, size, drawing: { layers } }] : [];
});
