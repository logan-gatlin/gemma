import { gp, instruments, readBuffer, transforms, ui } from "@gemma/core";
import { bounds, dash, flatten, markup, polyline, transform } from "@gemma/graphics";
import { previewBox } from "./primitives.js";
import { grip, pin as peg, proof } from "@gemma/graphics/board.js";
import { at, axes, chain, locate, memo, nearest, plan } from "./attachment.js";
import { cut } from "./clipping.js";
import { rhythm, unfold } from "./unfolding.js";

const { abs, atan2, ceil, cos, floor, hypot, max, min, PI, round, sin } = Math;
const degree = PI / 180;
const glass = { width: 264, radius: 70, axis: 26 }, table = { width: 300, height: 230, margin: 27 };
const arm = 22, reach = 11, field = { width: 300, height: 28 };
export const home = [32, 24];

const dot = (a, b) => a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const n2 = n => round(100 * n) / 100 || 0;
const trail = points => "M" + points.map(([x, y]) => n2(x) + " " + n2(y)).join("L");

const known = new Map();
export function recall(faces) {
  if (!faces) return faces;
  const key = JSON.stringify(faces), first = known.get(key) ?? faces;
  known.delete(key);
  known.set(key, first);
  if (known.size > 8) known.delete(known.keys().next().value);
  return first;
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
  const mix = (i, parts) => [0, 1, 2].map(k => parts.reduce((sum, part, j) => sum + part * position[3 * (i + j) + k], 0));
  return new Map(Array.from(triangles, ([id, own]) => {
    const kept = own.map(i => ({ i, ...shares(i) })).filter(({ area }) => area);
    if (!kept.length) return [id, null];
    const largest = kept.reduce((a, b) => b.area > a.area * 1.001 ? b : a), flat = (u, v) => mix(largest.i, largest.at(u, v));
    const size = hypot(...flat(1, 1).map((n, k) => n - flat(0, 0)[k])) || 1, stride = max(1, floor(kept.length / 64));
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
        if (parts?.every(n => n > -1e-5)) nodes[c][r] = mix(i, parts);
      }
    }
    return [id, { nodes }];
  }));
});

const blend = (a, b, t) => "#" + [1, 3, 5].map(i => {
  const [from, to] = [a, b].map(c => parseInt(c.slice(i, i + 2), 16));
  return round(from + (to - from) * t).toString(16).padStart(2, "0");
}).join("");
const light = [-0.4, 0.75, 0.53], back = "#1d3435";
const shade = normal => blend("#1a4742", "#5fb9a2", max(0, round(20 * (0.35 + 0.65 * dot(normal, light) / (hypot(...normal) || 1))) / 20));

const facing = points => points.reduce((sum, a, i) => {
  const b = points[(i + 1) % points.length];
  return cross(a, b).map((n, k) => sum[k] + n / 2);
}, [0, 0, 0]);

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
      return Array.from({ length: n }, (_, j) => [...place(a.map((from, k) => from + (b[k] - from) * j / n)), 0, 0, 0, 0]);
    }) }));
    if (!contours.length) return [];
    const middle = [(left + right) / 2, (bottom + top) / 2], o = place(middle);
    const [x, y] = [0, 1].map(k => place(middle.map((n, i) => n + (i === k ? cell[k] / 4 : 0))).map((n, i) => (n - o[i]) / (cell[k] / 4)));
    const map = [...x, ...y, ...o.map((n, i) => n - x[i] * middle[0] - y[i] * middle[1])];
    return [{ path: { contours }, fill: transform({ layers: [{ path: { contours: [] }, fill }] }, map).layers[0].fill }];
  }) };
}

export function folded({ mesh, faces, parent, placed, pieces, view, rows }) {
  const [around, above] = view.map(n => n * degree), { mint, low, ivory } = instruments;
  const { width } = glass, height = 35 * rows - 7, [cx, cy] = [width / 2, height / 2];
  const right = [cos(around), 0, -sin(around)], up = [-sin(around) * sin(above), cos(above), -cos(around) * sin(above)];
  const toward = [sin(around) * cos(above), sin(above), cos(around) * cos(above)];
  const look = v => [right, up, toward].map(axis => dot(axis, v));
  const missing = !mesh ? "No mesh" : !faces?.length ? "No faces" : null;
  let picture = "", stand = null;
  if (!missing) {
    const holder = transforms.solid(parent ?? transforms.identity(3)), solid = shapes(mesh), { sheets } = plan(faces);
    const parts = faces.flatMap(({ id, corners, neighbors }, i) => {
      const shape = solid.get(id);
      return shape ? [{ id, size: sheets[i].size, neighbors, shape,
        points: shape.flat ? corners.map(({ uv }) => shape.flat(...uv)) : shape.nodes.flat().filter(Boolean) }] : [];
    });
    const all = parts.flatMap(({ points }) => points), middle = [0, 1, 2].map(k => {
      const [low, high] = all.reduce(([low, high], p) => [min(low, p[k]), max(high, p[k])], [Infinity, -Infinity]);
      return (low + high) / 2 || 0;
    });
    const seen = p => look(transforms.direction(holder, p.map((n, k) => n - middle[k])));
    const scale = glass.radius / (max(...all.map(p => hypot(...seen(p)))) || 1), on = p => seen(p).map(n => n * scale);
    const mirrored = dot(cross(holder.x, holder.y), holder.z) < 0 ? -1 : 1, open = faces.some(({ neighbors }) => neighbors.includes(null));
    const front = points => mirrored * facing(points)[2] > 1e-6;
    const paint = (d, color) => `<path d="${d}" fill="${color}" stroke="${color}" stroke-width=".6"/>`;
    const edge = (d, near) => d && `<path d="${d}" fill="none" stroke="${mint}" stroke-opacity="${near ? 0.8 : 0.3}" stroke-width="1.2" stroke-linejoin="round"/>`;
    const flip = points => points.map(([x, y]) => [x, -y]), art = new Map(pieces?.map(({ face, drawing }) => [face, drawing]));
    const drawn = parts.flatMap(({ id, size, shape, points }, i) => {
      const drawing = art.get(id), depth = points => points.reduce((sum, p) => sum + p[2] / points.length, 0);
      if (shape.flat) {
        const outline = points.map(on), near = front(outline), d = trail(flip(outline)) + "Z";
        if (!near) return open ? [{ depth: depth(outline), svg: paint(d, back) + edge(d) }] : [];
        const [o, a, b] = [[0, 0], [1, 0], [0, 1]].map(uv => on(shape.flat(...uv)));
        const map = [(a[0] - o[0]) / size[0], (a[1] - o[1]) / size[0], (b[0] - o[0]) / size[1], (b[1] - o[1]) / size[1], o[0], o[1]];
        const normal = facing(outline).map(n => n * mirrored);
        return [{ depth: depth(outline), svg: paint(d, shade(normal)) + (drawing ? lay(drawing, map, `f${i}-`) : "") + edge(d, true) }];
      }
      const nodes = shape.nodes.map(column => column.map(p => p && on(p))), fills = new Map(), far = [];
      const cells = nodes.slice(1).map((_, c) => nodes[c].slice(1).map((_, r) => {
        const corners = [nodes[c][r], nodes[c + 1][r], nodes[c + 1][r + 1], nodes[c][r + 1]];
        if (corners.includes(null)) return null;
        const d = trail(flip(corners)) + "Z", near = front(corners);
        if (near) {
          const color = shade(facing(corners).map(n => n * mirrored));
          fills.set(color, (fills.get(color) ?? "") + d);
        } else far.push(d);
        return near;
      }));
      let rim = "";
      for (let k = 0; k < steps; k++) for (const [c, r, from, to] of [
        [k, 0, [k, 0], [k + 1, 0]], [steps - 1, k, [steps, k], [steps, k + 1]],
        [k, steps - 1, [k, steps], [k + 1, steps]], [0, k, [0, k], [0, k + 1]],
      ]) if (cells[c][r]) rim += trail(flip([nodes[from[0]][from[1]], nodes[to[0]][to[1]]]));
      const middles = nodes.flat().filter(Boolean);
      return [
        ...(open && far.length ? [{ depth: -Infinity, svg: paint(far.join(""), back) }] : []),
        ...(fills.size ? [{ depth: depth(middles), svg: Array.from(fills, ([color, d]) => paint(d, color)).join("") +
          (drawing ? markup(bend(drawing, size, nodes, cells.map(column => column.map(near => near === true))), { width: 0, height: 0, id: `f${i}-` }) : "") + edge(rim, true) }] : []),
      ];
    });
    picture = drawn.toSorted((a, b) => a.depth - b.depth).map(({ svg }) => svg).join("");
    if (placed) {
      const origin = transforms.point(holder, middle), tall = max(...["x", "y", "z"].map(key => hypot(...placed[key]))) || 1;
      stand = {
        near: mirrored * dot(cross(placed.x, placed.y), toward) > 0, foot: look(placed.origin.map((n, k) => n - origin[k])).map(n => n * scale),
        axes: ["x", "y", "z"].map((key, i) => ({ color: ["#ff7a66", "#5fdc92", "#6fb4ff"][i], tip: look(placed[key]).map(n => n * glass.axis / tall) })),
      };
    }
  }

  const layer = paint => instruments.face(width, height, paint).absolute().size(width, height);
  const board = gp.div().sizeFull().relative().child(layer(p => {
    p.well(0, 0, width, height);
    if (missing) p.text(cx, cy + 5, missing, low, 14);
  }).left(0).top(0));
  const inside = gp.div().absolute().left(3).top(3).size(width - 6, height - 6).overflowHidden();
  if (picture) inside.child(gp.svg(`<svg viewBox="${-cx} ${-cy} ${width} ${height}">${picture}</svg>`, { width, height })
    .absolute().left(-3).top(-3).size(width, height));
  if (stand) inside.child(layer(p => {
    const { near, foot, axes } = stand, [x, y] = [cx + foot[0], cy - foot[1]], dim = near ? "" : "70";
    for (const { color, tip } of axes.toSorted((a, b) => a.tip[2] - b.tip[2])) {
      const end = [x + tip[0], y - tip[1]];
      if (near) p.line(x, y, ...end, "#0c1517c0", 4.6);
      p.line(x, y, ...end, color + dim, 2.4);
    }
    p.draw.circle(x, y, 4.2, { fill: "#0c1517" });
    p.draw.circle(x, y, 2.9, near ? { fill: ivory } : { stroke: ivory, strokeWidth: 1 });
  }).left(-3).top(-3));
  return ui.fixed(width, height, board.child(inside).cursor("grab").onDrag(ui.action("look")));
}

const window = paint => ui.fixed(field.width, field.height, instruments.face(field.width, field.height, p => {
  p.well(0, 0, field.width, field.height);
  paint(p);
}));
const base = field.height / 2 + 4.6;
export function readings(letters, values, left = 10) {
  const cell = (field.width - left - 3) / letters.length;
  return window(p => letters.forEach((letter, i) => {
    p.text(left + i * cell, base, letter, instruments.low, 12, "start");
    p.number(values?.[i], { x: left + i * cell + 12, y: field.height / 2, width: cell - 20, size: 15, digits: 5 });
  }));
}
const words = (text, color) => window(p => p.text(10, base, text, color, 13, "start", field.width - 20));
export function place(faces, spot, fault) {
  if (fault) return words(fault, instruments.amber);
  if (!spot) return words("—", instruments.dim);
  const { name } = faces.find(({ id }) => id === spot.face);
  return window(p => {
    p.text(10, base, name, instruments.mint, 13, "start", 66);
    [["U", spot.u, 100], ["V", spot.v, 200]].forEach(([letter, value, x]) => {
      p.text(x, base, letter, instruments.low, 12, "start");
      p.number(value, { x: x + 12, y: field.height / 2, width: 76, size: 15, digits: 4 });
    });
  });
}
export function touched(faces, pieces) {
  if (!pieces) return words("—", instruments.dim);
  const names = pieces.map(({ face }) => faces?.find(({ id }) => id === face)?.name).filter(name => name !== undefined);
  return names.length ? words((names.length > 1 ? names.length + " pieces: " : "1 piece: ") + names.join(", "), instruments.mint)
    : words("None", instruments.low);
}

export function flat(faces, unit) {
  if (!faces?.length) return words("—", instruments.dim);
  const print = n => instruments.formatNumber("default", n * unit, { compact: true }).text;
  return words("Drawing, " + unfold(faces).size.map(print).join(" × ") + " px", instruments.mint);
}

function arrange(faces) {
  const sheet = unfold(faces), [w, h] = sheet.size;
  const scale = min((table.width - 2 * table.margin) / (w || 1), (table.height - 2 * table.margin) / (h || 1));
  return { ...sheet, scale, px: ([x, y]) => [table.width / 2 + x * scale, table.height / 2 - y * scale] };
}
const turned = ([a, b, c, d], [x, y]) => [a * x + c * y, b * x + d * y];
const inverse = ([a, b, c, d, e, f]) => {
  const area = a * d - b * c, turn = [d / area, -b / area, -c / area, a / area];
  return [...turn, ...turned(turn, [-e, -f])];
};

function planted(faces, spot, { places, scale }) {
  const place = places[plan(faces).index.get(spot.face)], edge = [table.width, table.height].map(n => (n / 2 - 10) / scale);
  return {
    foot: at(place, spot.point).map((n, i) => max(-edge[i], min(edge[i], n))),
    ways: chain([...place.slice(0, 4), 0, 0], [...spot.turn, 0, 0]),
  };
}

const sheetsFor = (inputs, connected) => connected.includes("mesh") || connected.includes("faces") ? inputs.faces : previewBox().faces;
export const actions = {
  look({ start, dx, dy }) {
    if (!dx && !dy) return {};
    const pace = 110, [around, above] = [start.view[0] - dx * pace, start.view[1] + dy * pace];
    const next = [((around + 180) % 360 + 360) % 360 - 180, max(-90, min(90, above))];
    return { view: next.every((n, i) => abs(n - home[i]) < 4) ? home : next.map(n => round(10 * n) / 10) };
  },
  pin({ start, inputs, connected, dx, dy, shift }) {
    const faces = sheetsFor(inputs, connected), keys = ["face", "u", "v"], free = keys.map(key => !connected.includes(key));
    const values = keys.map((key, i) => free[i] ? start[key] : inputs[key]);
    if (!faces?.length || values.includes(null) || !dx && !dy) return {};
    const [face, u, v] = values, spot = locate(faces, { face, u, v });
    if (!spot) return {};
    const sheet = arrange(faces), { cells, sheets, index } = plan(faces), { foot, ways } = planted(faces, spot, sheet);
    const by = [dx, -dy].map(n => n * 2 * reach / sheet.scale * (shift ? 0.1 : 1));
    const settle = (n, size) => (shift ? undefined : [0, 0.5, 1].find(stop => abs(n - stop) * size * sheet.scale < 3)) ??
      Number(n.toFixed(shift ? 3 : 2));
    if (free.every(Boolean)) {
      const hand = foot.map((n, i) => n + by[i]);
      let best = { away: Infinity };
      cells.forEach(cell => {
        const found = nearest(cell, at(inverse(sheet.places[cell.face]), hand));
        if (found.away < best.away) best = { ...found, ...cell };
      });
      const { id, size } = sheets[best.face];
      return { face: id, u: settle(best.point[0] / size[0], size[0]), v: settle(best.point[1] / size[1], size[1]) };
    }
    const { size } = sheets[index.get(face)], way = turned(inverse(ways), by);
    return Object.fromEntries([["u", u, 0], ["v", v, 1]].filter((_, i) => free[i + 1])
      .map(([key, from, i]) => [key, settle(max(0, min(1, from + way[i] / size[i])), size[i])]));
  },
  turn({ config, start, inputs, connected, dx, dy, shift }) {
    const faces = sheetsFor(inputs, connected), [face, u, v] = ["face", "u", "v"].map(key => connected.includes(key) ? inputs[key] : start[key]);
    if (!faces?.length || [face, u, v].includes(null) || !dx && !dy) return {};
    const spot = locate(faces, { face, u, v });
    if (!spot) return {};
    const { ways } = planted(faces, spot, arrange(faces)), tip = pointer(ways, start.angle);
    const [x, y] = turned(inverse(ways), [tip[0] + dx * 2 * reach, tip[1] - dy * 2 * reach]), step = shift ? 15 : 1;
    const degrees = round(atan2(y, x) / degree / step) * step;
    return { angle: degrees + 360 * round((config.angle - degrees) / 360) };
  },
};
function pointer(ways, angle) {
  const tip = turned(ways, turned(axes({ turn: [1, 0, 0, 1] }, angle), [1, 0])), length = hypot(...tip) || 1;
  return tip.map(n => n * arm / length);
}

export function mat({ preview, faces, spot, angle, net, unit, bare, held, fixed }) {
  const { width, height } = table, sheet = faces?.length ? arrange(faces) : null, { linear } = gp;
  const layer = paint => instruments.face(width, height, paint).absolute().left(0).top(0).size(width, height);
  const board = gp.div().sizeFull().relative().child(layer(p => {
    const { draw, path } = p, pitch = 22;
    p.opening(0, 0, width, height);
    draw.rect(1, 1, width - 2, height - 2, { radius: 3, fill: linear("#2c6354", "#245246") });
    let grid = "";
    for (let x = width / 2 % pitch; x < width; x += pitch) grid += `M${x} 1V${height - 1}`;
    for (let y = height / 2 % pitch; y < height; y += pitch) grid += `M1 ${y}H${width - 1}`;
    path(grid, "#d8f0e01e", 0.8);
    if (!sheet) return p.text(width / 2, height / 2 + 5, "No faces", "#c9e2d6", 14);
    if (bare) return;
    const outline = by => sheet.outlines.map(points => trail(points.map(q => sheet.px(q).map((n, i) => n + by[i]))) + "Z").join("");
    draw.path(outline([0.8, 2]), { fill: "#0b101340", nonzero: true });
    draw.path(outline([0, 0]), { fill: "#f7f3e6", nonzero: true });
  }));
  if (sheet) {
    const art = { layers: net?.layers.filter(({ stroke }) => !stroke) ?? [] };
    if (art.layers.length) board.child(gp.div().absolute().left(1).top(1).size(width - 2, height - 2).overflowHidden()
      .child(gp.svg(`<svg viewBox="0 0 ${width} ${height}">${markup(art, { width, height, scale: sheet.scale / unit })}</svg>`, { width, height })
        .absolute().left(-1).top(-1).size(width, height)));
    const place = spot && planted(faces, spot, sheet), [x, y] = place ? sheet.px(place.foot) : [];
    const tip = place && !spot.lost && angle !== null ? pointer(place.ways, angle) : null, end = tip && [x + tip[0], y - tip[1]];
    board.child(layer(p => {
      const { draw, path } = p, ink = bare ? "#eaf5ee" : "#263034";
      const dashes = sheet.folds.map(edge => edge.map(sheet.px)).flatMap(edge => dash({ contours: [polyline(edge)] }, rhythm(edge, 1)).contours);
      if (dashes.length) path(dashes.map(({ knots }) => trail(knots)).join(""), ink + "b0", 1.1);
      if (sheet.outlines.length) path(sheet.outlines.map(points => trail(points.map(sheet.px)) + "Z").join(""), ink, 1.4);
      faces.forEach(({ id }, i) => {
        const corners = sheet.corners[i].map(sheet.px), [a, b, c] = [corners[0], corners[1], corners.at(-1)];
        const [one, two] = [b, c].map(q => hypot(q[0] - a[0], q[1] - a[1]));
        if (min(one, two) < 22) return;
        const [tx, ty] = a.map((n, k) => n + 8 * (b[k] - a[k]) / one + 8 * (c[k] - a[k]) / two);
        p.text(tx, ty + 4, String(id), ink + "c0", 11);
      });
      if (tip) {
        p.rod(x, y, ...end, 3.4);
        draw.circle(...end, 5, { fill: fixed ? "#59666b" : "#6e1a12", shadow: p.cast(1.2) });
        draw.circle(...end, 4, { fill: fixed ? linear("#e4e9e9", "#98a4a8") : linear("#ff8a70", "#c8281a") });
      }
      if (preview) proof(p);
      if (place) peg(p, [x, y], { cross: true, locked: held });
      draw.rect(0.5, 0.5, width - 1, height - 1, { radius: 4, stroke: "#5e686b", strokeWidth: 1 });
      p.lip(0, 0, width, height, { ends: 5 });
    }));
    if (tip && !fixed) board.child(grip(end, "turn", reach));
    if (place && !held) board.child(grip([x, y], "pin", reach));
  } else board.child(layer(p => p.lip(0, 0, width, height, { ends: 5 })));
  return ui.fixed(width, height, board);
}
