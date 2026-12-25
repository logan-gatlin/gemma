import { gp, instruments, readBuffer, ui, vectors } from "@gemma/core";
import { bounds, flatten, markup, transform } from "@gemma/graphics";
import { grip, pin as peg } from "@gemma/graphics/board.js";
import { memo } from "@gemma/graphics/drawing.js";
import { along, distance, inverse, locate, plan, pose } from "./attachment.js";
import { cut } from "./clipping.js";
import { behind, orbit, shade, turned } from "./orbit.js";
import { previewBox } from "./primitives.js";

const { abs, atan2, ceil, floor, hypot, max, min, PI, round } = Math, { cross, dot, minus, mix, plus, times } = vectors;
const degree = PI / 180, arm = 40;
export const reach = 11, width = 300;

export function mark(outline) {
  const corners = outline.map(p => p.slice(0, 2)), middle = times(corners.reduce((sum, p) => plus(sum, p)), 1 / corners.length);
  const clear = p => corners.every((from, i) => {
    const way = minus(corners.at(i - 1), from), long = dot(way, way), on = long ? dot(minus(p, from), way) / long : 0;
    return distance(p, plus(from, way, max(0, min(1, on)))) >= 7.5;
  });
  return Array.from({ length: 41 }, (_, i) => mix(corners[0], middle, i / 40)).find(clear);
}

const steps = 12;
const shapes = memo(mesh => {
  const [position, uv, face] = ["position", "uv", "face"].map(key => readBuffer(mesh, key)), triangles = new Map();
  for (let i = 0; i < face.length; i += 3) {
    if (!triangles.has(face[i])) triangles.set(face[i], []);
    triangles.get(face[i]).push(i);
  }
  const shares = i => {
    const [u, v, u1, v1, u2, v2] = uv.subarray(2 * i, 2 * i + 6), [a, b, c, d] = [u1 - u, v1 - v, u2 - u, v2 - v], area = a * d - b * c;
    if (!area) return null;
    return { area: abs(area), box: [u, v, u1, v1, u2, v2], at: (s, t) => {
      const one = ((s - u) * d - c * (t - v)) / area, two = (a * (t - v) - (s - u) * b) / area;
      return [1 - one - two, one, two];
    } };
  };
  const weigh = (i, parts) => [0, 1, 2].map(k => parts.reduce((sum, part, j) => sum + part * position[3 * (i + j) + k], 0));
  return new Map(Array.from(triangles, ([id, own]) => {
    const kept = own.map(i => ({ i, ...shares(i) })).filter(({ area }) => area);
    if (!kept.length) return [id, null];
    const largest = kept.reduce((a, b) => b.area > a.area * 1.001 ? b : a), flat = (u, v) => weigh(largest.i, largest.at(u, v));
    const size = hypot(...minus(flat(1, 1), flat(0, 0))) || 1, stride = max(1, floor(kept.length / 64));
    if (kept.every(({ i }, n) => n % stride || [i, i + 1, i + 2].every(j =>
      flat(uv[2 * j], uv[2 * j + 1]).every((n, k) => abs(n - position[3 * j + k]) < 1e-4 * size)))) return [id, { flat }];
    const nodes = Array(steps + 1).fill().map(() => Array(steps + 1).fill(null));
    for (const { i, box, at } of kept) {
      const range = axis => [floor, ceil].map((_, end) => {
        const all = [box[axis], box[2 + axis], box[4 + axis]].map(n => n * steps);
        return end ? min(steps, floor(max(...all) + 1e-6)) : max(0, ceil(min(...all) - 1e-6));
      });
      const [[c0, c1], [r0, r1]] = [range(0), range(1)];
      for (let c = c0; c <= c1; c++) for (let r = r0; r <= r1; r++) {
        const parts = nodes[c][r] ? null : at(c / steps, r / steps);
        if (parts?.every(n => n > -1e-5)) nodes[c][r] = weigh(i, parts);
      }
    }
    return [id, { nodes }];
  }));
});

const facing = points => points.reduce((sum, a, i) => plus(sum, cross(a, points[(i + 1) % points.length]), 0.5), [0, 0, 0]);

function lay(drawing, [a, b, c, d, e, f], id) {
  const large = 100 * max(1, hypot(a, b), hypot(c, d));
  return `<g transform="matrix(${[a, -b, -c, d].map(n => n / large).join(" ")} ${e} ${-f})">` +
    markup(drawing, { width: 0, height: 0, scale: large, id }) + "</g>";
}

function bend(drawing, [w, h], nodes, shown) {
  const place = ([x, y]) => {
    const [u, v] = [x / w * steps, y / h * steps], c = max(0, min(steps - 1, floor(u))), r = max(0, min(steps - 1, floor(v)));
    const [s, t] = [u - c, v - r], corners = [nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1], nodes[c][r + 1]];
    const parts = [(1 - s) * (1 - t), s * (1 - t), s * t, (1 - s) * t];
    return [0, 1].map(k => corners.reduce((sum, corner, i) => sum + parts[i] * (corner?.[k] ?? 0), 0));
  };
  const cell = [w / steps, h / steps];
  return { layers: drawing.layers.flatMap(({ path, fill }) => {
    const [left, bottom, right, top] = bounds(path) ?? [0, 0, 0, 0];
    const [c0, r0] = [left / cell[0], bottom / cell[1]].map(n => max(0, floor(n + 1e-9)));
    const [c1, r1] = [right / cell[0], top / cell[1]].map(n => min(steps, ceil(n - 1e-9)));
    const runs = [];
    let hidden = false;
    for (let r = r0; r < r1; r++) for (let c = c0, from = null; c <= c1; c++) {
      const open = c < c1 && shown[c][r];
      hidden ||= c < c1 && !open;
      if (open) from ??= c;
      else if (from !== null) runs.push([from, c, r]), from = null;
    }
    const kept = hidden ? runs.flatMap(([from, to, r]) => {
      const [x0, y0, x1, y1] = [from * cell[0], r * cell[1], to * cell[0], (r + 1) * cell[1]];
      return cut(path.contours, [[x0, y0], [x1, y0], [x1, y1], [x0, y1]], 1e-9 * max(w, h));
    }) : path.contours;
    const contours = flatten({ contours: kept }, 0.02 * min(...cell)).map(({ points }) => ({ closed: true, knots: points.flatMap((a, i) => {
      const b = points[(i + 1) % points.length], n = max(1, ceil(max(...cell.map((size, k) => abs(b[k] - a[k]) / size)) - 1e-6));
      return Array.from({ length: n }, (_, j) => [...place(mix(a, b, j / n)), 0, 0, 0, 0]);
    }) }));
    if (!contours.length) return [];
    const middle = [(left + right) / 2, (bottom + top) / 2], o = place(middle);
    const [x, y] = [0, 1].map(k => place(middle.map((n, i) => n + (i === k ? cell[k] / 4 : 0))).map((n, i) => (n - o[i]) / (cell[k] / 4)));
    const map = [...x, ...y, ...plus(plus(o, x, -middle[0]), y, -middle[1])];
    return [{ path: { contours }, fill: transform({ layers: [{ path: { contours: [] }, fill }] }, map).layers[0].fill }];
  }) };
}

function stage(mesh, view, height) {
  const { look } = orbit(view), solid = shapes(mesh), { sheets } = plan(mesh.faces);
  const parts = mesh.faces.flatMap(({ id, corners }, i) => {
    const shape = solid.get(id);
    return shape ? [{ id, i, size: sheets[i].size, shape,
      points: shape.flat ? corners.map(uv => shape.flat(...uv)) : shape.nodes.flat().filter(Boolean) }] : [];
  });
  const all = parts.flatMap(({ points }) => points), middle = [0, 1, 2].map(k => {
    const [low, high] = all.reduce(([low, high], p) => [min(low, p[k]), max(high, p[k])], [Infinity, -Infinity]);
    return (low + high) / 2 || 0;
  });
  const seen = p => look(minus(p, middle));
  const scale = 0.4 * min(width, height) / (all.reduce((most, p) => max(most, hypot(...seen(p))), 0) || 1);
  return { look, parts, scale, on: p => times(seen(p), scale) };
}

function painted({ parts, on }, faces, pieces) {
  const open = faces.some(({ neighbors }) => neighbors.includes(null));
  const front = points => facing(points)[2] > 1e-6, { mint } = instruments;
  const paint = (d, color) => `<path d="${d}" fill="${color}" stroke="${color}" stroke-width=".6"/>`;
  const edge = (d, near) => d && `<path d="${d}" fill="none" stroke="${mint}" stroke-opacity="${near ? 0.8 : 0.3}" stroke-width="1.2" stroke-linejoin="round"/>`;
  const flip = points => points.map(([x, y]) => [x, -y]), art = new Map(pieces?.map(({ face, drawing }) => [face, drawing]));
  const drawn = parts.flatMap(({ id, i, size, shape, points }) => {
    const drawing = art.get(id), depth = points => points.reduce((sum, p) => sum + p[2] / points.length, 0);
    if (shape.flat) {
      const outline = points.map(on), near = front(outline), d = gp.trail(flip(outline), true);
      if (!near) return open ? [{ depth: depth(outline), svg: paint(d, behind) + edge(d) }] : [];
      const [o, a, b] = [[0, 0], [1, 0], [0, 1]].map(uv => on(shape.flat(...uv)));
      const map = [(a[0] - o[0]) / size[0], (a[1] - o[1]) / size[0], (b[0] - o[0]) / size[1], (b[1] - o[1]) / size[1], o[0], o[1]];
      return [{ depth: depth(outline), svg: paint(d, shade(facing(outline))) + (drawing ? lay(drawing, map, `f${i}-`) : "") + edge(d, true) }];
    }
    const nodes = shape.nodes.map(column => column.map(p => p && on(p))), fills = new Map(), far = [];
    const cells = nodes.slice(1).map((_, c) => nodes[c].slice(1).map((_, r) => {
      const corners = [nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1], nodes[c][r + 1]];
      if (corners.includes(null)) return null;
      const d = gp.trail(flip(corners), true), near = front(corners);
      if (near) {
        const color = shade(facing(corners));
        fills.set(color, (fills.get(color) ?? "") + d);
      } else far.push(d);
      return near;
    }));
    let rim = "";
    for (let k = 0; k < steps; k++) for (const [c, r, from, to] of [
      [k, 0, [k, 0], [k + 1, 0]], [steps - 1, k, [steps, k], [steps, k + 1]],
      [k, steps - 1, [k, steps], [k + 1, steps]], [0, k, [0, k], [0, k + 1]],
    ]) if (cells[c][r]) rim += gp.trail(flip([nodes[from[0]][from[1]], nodes[to[0]][to[1]]]));
    return [
      ...(open && far.length ? [{ depth: -Infinity, svg: paint(far.join(""), behind) }] : []),
      ...(fills.size ? [{ depth: depth(nodes.flat().filter(Boolean)), svg: Array.from(fills, ([color, d]) => paint(d, color)).join("") +
        (drawing ? markup(bend(drawing, size, nodes, cells.map(column => column.map(near => near === true))), { width: 0, height: 0, id: `f${i}-` }) : "") + edge(rim, true) }] : []),
    ];
  });
  return drawn.toSorted((a, b) => a.depth - b.depth).map(({ svg }) => svg).join("");
}

function* marks(scene, faces) {
  for (const { id, i, shape } of scene.parts) {
    const outline = faces[i].corners.map(([u, v]) => shape.flat ? shape.flat(u, v) : shape.nodes[round(u * steps)]?.[round(v * steps)]);
    const points = outline.every(Boolean) ? outline.map(scene.on) : [], at = points.length && facing(points)[2] > 0 && mark(points);
    if (at && struck(scene, faces, at)?.id === id) yield { id, at };
  }
}

const footing = ({ look, on }, { x, y, z, origin }) => ({
  foot: on(origin), near: look(z)[2] > 0, tips: [x, y, z].map(axis => times(look(axis), arm)),
});
const upright = tip => hypot(tip[0], tip[1]) > reach;

export function tag(p, [x, y], id, chosen, ink, size) {
  if (chosen) p.draw.circle(x, y, 8.5, { fill: instruments.amber, shadow: p.cast(1) });
  p.text(x, y + 4, String(id), chosen ? "#1a2023" : ink, size);
}

export function solid({ mesh, view, height, chosen, pieces, placed, preview, held, fixed }) {
  const [cx, cy] = [width / 2, height / 2], scene = mesh?.faces.length ? stage(mesh, view, height) : null;
  const layer = paint => instruments.face(width, height, paint).absolute().left(0).top(0).size(width, height);
  const board = gp.div().sizeFull().relative().child(layer(p => {
    p.well(0, 0, width, height);
    if (!scene) p.note("—");
  }));
  const tall = min(width, height);
  if (scene) board.child(gp.svg(`<svg viewBox="${-cx} ${-tall / 2} ${width} ${tall}">${painted(scene, mesh.faces, pieces)}</svg>`, { width, height: tall })
    .absolute().left(0).top(cy - tall / 2).size(width, tall));
  const stand = scene && placed && footing(scene, placed), spot = stand && [cx + stand.foot[0], cy - stand.foot[1]];
  const end = tip => [spot[0] + tip[0], spot[1] - tip[1]];
  board.child(layer(p => {
    const { draw } = p, { linear } = gp;
    if (scene) for (const { id, at: [x, y] } of marks(scene, mesh.faces)) {
      if (id !== chosen) p.text(cx + x, cy - y + 5, String(id), "#0c1517b0", 12);
      tag(p, [cx + x, cy - y], id, id === chosen, instruments.ivory, 12);
    }
    if (preview) p.veil();
    if (!stand) return;
    const dim = stand.near ? "" : "70";
    for (const [i, tip] of [...stand.tips.entries()].toSorted(([, a], [, b]) => a[2] - b[2])) {
      if (stand.near) p.line(...spot, ...end(tip), "#0c1517c0", 4.6);
      p.line(...spot, ...end(tip), instruments.axisGlow[i] + dim, 2.4);
    }
    if (!fixed && upright(stand.tips[0])) draw.circle(...end(stand.tips[0]), 5, { fill: linear("#ff8a70", "#c8281a"), stroke: "#6e1a12", shadow: p.cast(1.2) });
    peg(p, spot, { cross: true, locked: held });
  }));
  board.child(gp.div().absolute().inset(0).cursor("grab").onDrag(ui.action("look")));
  if (stand && !fixed && upright(stand.tips[0])) board.child(grip(end(stand.tips[0]), "turn", reach));
  if (stand && !held) board.child(grip(spot, "pin", reach));
  return ui.fixed(width, height, board);
}

export function start({ start, inputs, connected }) {
  const mesh = connected.includes("mesh") ? inputs.mesh : previewBox(), keys = ["face", "u", "v"];
  const [face, u, v, rotation] = [...keys, "rotation"].map(key => connected.includes(key) ? inputs[key] : start[key]);
  const spot = mesh && ![face, u, v].includes(null) ? locate(mesh.faces, { face, u, v }) : null;
  return { mesh, spot, face, u, v, rotation, free: keys.filter(key => !connected.includes(key)) };
}
export const settle = (n, pixels, fine) => (fine ? undefined : [0, 0.5, 1].find(stop => abs(n - stop) * pixels < 3)) ?? Number(n.toFixed(fine ? 3 : 2));
export function turn({ config, dx, dy, shift }, ways, tip) {
  const [x, y] = along(inverse([...ways, 0, 0]), [tip[0] + dx * 2 * reach, tip[1] - dy * 2 * reach]), step = shift ? 15 : 1;
  const degrees = round(atan2(y, x) / degree / step) * step;
  return Number.isFinite(degrees) ? { rotation: degrees + 360 * round((config.rotation - degrees) / 360) } : {};
}

function* triangles({ parts, on }, faces, only) {
  const { cells } = plan(faces);
  for (const { id, i, size, shape } of parts) {
    if (only !== undefined && id !== only) continue;
    const point = (uv, at) => ({ uv, at: on(at) });
    if (shape.flat) for (const { points } of cells.filter(({ face }) => face === i)) {
      const [first, ...rest] = points.map(p => p.map((n, k) => n / size[k])).map(uv => point(uv, shape.flat(...uv)));
      for (let k = 1; k < rest.length; k++) yield { id, size, corners: [first, rest[k - 1], rest[k]] };
    } else {
      const nodes = shape.nodes.map((column, c) => column.map((at, r) => at && point([c / steps, r / steps], at)));
      for (let c = 0; c < steps; c++) for (let r = 0; r < steps; r++)
        for (const corners of [[nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1]], [nodes[c][r], nodes[c + 1][r + 1], nodes[c][r + 1]]])
          if (!corners.includes(null)) yield { id, size, corners };
    }
  }
}

function shares(corners, hand) {
  const [a, b, c] = corners.map(({ at }) => at), [one, two, out] = [b, c, hand].map(p => minus(p, a));
  const area = one[0] * two[1] - one[1] * two[0];
  const s = (out[0] * two[1] - out[1] * two[0]) / area, t = (one[0] * out[1] - one[1] * out[0]) / area;
  if (s >= 0 && t >= 0 && s + t <= 1) return { away: 0, parts: [1 - s - t, s, t] };
  let best = { away: Infinity };
  for (const k of [0, 1, 2]) {
    const n = (k + 1) % 3, from = corners[k].at, way = minus(corners[n].at, from), long = way[0] ** 2 + way[1] ** 2;
    const on = long ? max(0, min(1, ((hand[0] - from[0]) * way[0] + (hand[1] - from[1]) * way[1]) / long)) : 0;
    const away = distance(plus(from, way, on), hand);
    if (away < best.away) best = { away, parts: [0, 1, 2].map(i => i === k ? 1 - on : i === n ? on : 0) };
  }
  return best;
}

function struck(scene, faces, hand, only) {
  let best = null;
  for (const { id, size, corners } of triangles(scene, faces, only)) {
    const { away, parts } = shares(corners, hand), weigh = values => dot(parts, values);
    const depth = weigh(corners.map(({ at }) => at[2]));
    if (!best || away < best.away - 1e-6 || away <= best.away + 1e-6 && depth > best.depth)
      best = { away, depth, id, size, uv: [0, 1].map(k => weigh(corners.map(({ uv }) => uv[k]))) };
  }
  return best;
}

export const actions = height => ({
  look: drag => turned(drag, [width, height]),
  pin(drag) {
    const { start: { view }, dx, dy, shift } = drag, { mesh, spot, face, free } = start(drag), placed = spot && pose(mesh, spot, 0);
    if (!placed || !dx && !dy) return {};
    const scene = stage(mesh, view, height), hand = plus(scene.on(placed.origin).slice(0, 2), [dx, -dy], 2 * reach * (shift ? 0.1 : 1));
    const best = struck(scene, mesh.faces, hand, free.includes("face") && free.length === 3 ? undefined : face);
    if (!best) return {};
    const [u, v] = best.uv.map((n, i) => settle(n, best.size[i] * scene.scale, shift)), found = { face: best.id, u, v };
    return Object.fromEntries(free.map(key => [key, found[key]]));
  },
  turn(drag) {
    const { mesh, spot, rotation } = start(drag), [flat, now] = spot && rotation !== null ? [0, rotation].map(angle => pose(mesh, spot, angle)) : [];
    if (!flat || !drag.dx && !drag.dy) return {};
    const { look } = stage(mesh, drag.start.view, height), [x, y] = [flat.x, flat.y].map(look);
    return turn(drag, [x[0], x[1], y[0], y[1]], times(look(now.x), arm));
  },
});
