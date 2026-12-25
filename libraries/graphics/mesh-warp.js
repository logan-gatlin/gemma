import { array, choice, gp, input, instruments, integer, struct, texture, ui, union, vector } from "@gemma/core";
import { pin } from "./board.js";
import { pass } from "./pass.js";
import { copies, edgeKinds, scaled } from "./resample.js";

const { abs, ceil, floor, hypot, max, min, round } = Math;
const most = 32, across = 8;

const net = `struct Corner { @builtin(position) at: vec4f, @location(0) part: vec2f }
fn blend(t: f32) -> vec4f {
  return 0.5 * vec4f(((2.0 - t) * t - 1.0) * t, (3.0 * t - 5.0) * t * t + 2.0, ((4.0 - 3.0 * t) * t + 1.0) * t, (t - 1.0) * t * t);
}
fn slope(t: f32) -> vec4f {
  return 0.5 * vec4f((4.0 - 3.0 * t) * t - 1.0, (9.0 * t - 10.0) * t, (8.0 - 9.0 * t) * t + 1.0, (3.0 * t - 2.0) * t);
}
fn mixed(cell: vec2i, x: vec4f, y: vec4f) -> vec2f {
  var sum = vec2f(0);
  for (var j = 0; j < 4; j++) {
    for (var i = 0; i < 4; i++) { sum += x[i] * y[j] * settings.knots[(cell.y + j) * i32(settings.cells.x + 3.0) + cell.x + i].xy; }
  }
  return sum;
}
@vertex fn passCorner(@builtin(vertex_index) index: u32) -> Corner {
  let cells = vec2i(settings.cells);
  let steps = vec2i(settings.steps);
  let inner = cells * steps;
  let row = inner.x + 2;
  let rim = 2 * row + 2 * inner.y;
  let quad = i32(index / 6);
  var spot = vec2i((quad - rim) % inner.x, (quad - rim) / inner.x) + 1;
  if (quad < 2 * row) { spot = vec2i(quad % row, (quad / row) * (inner.y + 1)); }
  else if (quad < rim) { spot = vec2i((quad - 2 * row) % 2 * (inner.x + 1), 1 + (quad - 2 * row) / 2); }
  spot += (vec2i(50, 44) >> vec2u(index % 6)) & vec2i(1);
  let held = clamp(spot - 1, vec2i(0), inner);
  let out = spot - 1 - held;
  let cell = min(held / steps, cells - 1);
  let t = vec2f(held - cell * steps) / settings.steps;
  let x = blend(t.x);
  let y = blend(t.y);
  var at = mixed(cell, x, y);
  var part = vec2f(held) / vec2f(inner);
  if (out.x != 0) {
    let way = mixed(cell, slope(t.x), y);
    let long = max(length(way), 1e-3);
    at += f32(out.x) * settings.far * way / long;
    part.x += f32(out.x) * settings.far / long / settings.cells.x;
  }
  if (out.y != 0) {
    let way = mixed(cell, x, slope(t.y));
    let long = max(length(way), 1e-3);
    at += f32(out.y) * settings.far * way / long;
    part.y += f32(out.y) * settings.far / long / settings.cells.y;
  }
  return Corner(vec4f(vec2f(2, -2) * at / settings.size + vec2f(-1, 1), 0, 1), part);
}`;

const code = (edges, count) => scaled(edges, count) + `fn draw(at: vec2f, part: vec2f) -> vec4f {
  let slopes = vec2f(length(vec2f(dpdx(part.x), dpdy(part.x))), length(vec2f(dpdx(part.y), dpdy(part.y))));${edges === "Clear" ? `
  let inside = saturate((0.5 - abs(part - 0.5)) / max(slopes, vec2f(1e-9)) + 0.5);
  return inside.x * inside.y * scaled(saturate(part), slopes);` : `
  return scaled(part, slopes);`}
}`;

const own = ({ width, height }, [columns, rows]) => Array.from({ length: columns * rows }, (_, i) =>
  [width * (i % columns / (columns - 1) - 0.5), height * (0.5 - floor(i / columns) / (rows - 1))]);

function pointsOf(points, size, grid) {
  if (!points.length) return own(size, grid);
  const [columns, rows] = grid, count = columns * rows;
  if (points.length !== count) throw `A grid of ${columns} × ${rows} takes ${count} points, not ${points.length}.`;
  return points.map(point => (point.position ?? point).slice(0, 2));
}

const beyond = line => [line[0].map((n, i) => 2 * n - line[1][i]), ...line, line.at(-1).map((n, i) => 2 * n - line.at(-2)[i])];
const knotsOf = (points, [columns, rows]) => beyond(Array.from({ length: rows }, (_, y) => beyond(points.slice(y * columns, (y + 1) * columns)).flat()))
  .map(row => Array.from({ length: columns + 2 }, (_, x) => row.slice(2 * x, 2 * x + 2)));
const blend = t => [((2 - t) * t - 1) * t, (3 * t - 5) * t * t + 2, ((4 - 3 * t) * t + 1) * t, (t - 1) * t * t].map(n => n / 2);

function surface(knots) {
  const cells = [knots[0].length - 3, knots.length - 3];
  return (...at) => {
    const [x, y] = at.map((n, i) => min(floor(n), cells[i] - 1)), [across, down] = [blend(at[0] - x), blend(at[1] - y)], sum = [0, 0];
    for (let j = 0; j < 4; j++) for (let i = 0; i < 4; i++) {
      const weight = across[i] * down[j], knot = knots[y + j][x + i];
      sum[0] += weight * knot[0], sum[1] += weight * knot[1];
    }
    return sum;
  };
}

const finer = line => line.slice(1, -1).flatMap((point, i, all) => i + 1 < all.length ? [point, point.map((n, k) => (9 * (n + line[i + 2][k]) - line[i][k] - line[i + 3][k]) / 16)] : [point]);

function steepest(knots, { width, height }) {
  const lines = knots.map(finer), places = lines[0].map((_, x) => finer(lines.map(line => line[x]))), columns = places.length - 1, rows = places[0].length - 1;
  let steep = 1;
  for (let x = 0; x < columns; x++) for (let y = 0; y < rows; y++) {
    const [a, b, c] = [places[x][y], places[x + 1][y], places[x][y + 1]], u = [b[0] - a[0], b[1] - a[1]], v = [c[0] - a[0], c[1] - a[1]], area = abs(u[0] * v[1] - u[1] * v[0]);
    steep = max(steep, hypot(...v) * width / area / columns, hypot(...u) * height / area / rows);
  }
  return min(steep, 256);
}

function warped(image, points, grid, edges) {
  const { width, height } = image.texture, cells = grid.map(n => n - 1), knots = knotsOf(points, grid);
  const steps = [width, height].map((n, i) => min(64, ceil(n / cells[i] / across))), inner = cells.map((n, i) => n * steps[i]);
  const images = copies(image, steepest(knots, image.texture));
  return pass({
    width, height, images, net, code: code(edges, images.length), corners: 6 * (inner[0] + 2) * (inner[1] + 2),
    settings: { size: [width, height], cells, steps, far: edges === "Clear" ? 2 : 2 * (width + height), knots: knots.flat().map(([x, y]) => [width / 2 + x, height / 2 - y, 0, 0]) },
  });
}

const face = { width: 266, height: 182 }, margin = 26, center = [face.width / 2, face.height / 2];
const scaleOf = ({ width, height }) => min((face.width - 2 * margin) / width, (face.height - 2 * margin) / height);
const pinsOf = (points, size) => {
  const scale = scaleOf(size);
  return points.map(([x, y]) => [max(8, min(face.width - 8, center[0] + x * scale)), max(8, min(face.height - 8, center[1] - y * scale))]);
};
function grabbed({ image, points: given }, grid, { x, y }) {
  const points = pointsOf(given, image.texture, grid), away = pinsOf(points, image.texture).map(at => hypot(at[0] - x, at[1] - y)), near = min(...away);
  return { points, i: near < 12 ? away.indexOf(near) : -1 };
}
const some = (count, gap) => {
  const by = ceil(12 / gap);
  return Array.from({ length: count }, (_, i) => i).filter(i => i === count - 1 || i % by === 0 && i < count - by);
};
const dots = (spots, r) => spots.map(([x, y]) => `M${gp.point([x - r, y])}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1 ${-2 * r} 0Z`).join("");
const line = (count, steps, place) => gp.trail(Array.from({ length: steps * (count - 1) + 1 }, (_, i) => place(i / steps)));

export default {
  name: "Mesh Warp",
  description: "Bend a picture by a grid of points that you pull",
  tags: ["distort", "grid", "liquify", "bezier warp", "puppet", "bend", "bulge", "wave", "deform", "lattice", "displace", "reshape", "flag", "perspective", "projection mapping", "curved surface"],
  accent: "#ff9d6e",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 3.5C6 1.8 11 5 15.5 2.8V14.5C11 16.8 6.5 13 2.5 15Z" fill="currentColor" fill-opacity=".25"/><path d="M2.5 9.2C7 7 9 12 15.5 8.7M9 3.4C7.5 7 11.5 10 9 14.7"/><circle cx="9.4" cy="9.6" r="2" fill="currentColor" stroke="none"/>
  </svg>`,
  inputs: {
    image: [texture(), "The picture to bend."],
    points: input(array(union(vector(2), vector(3), struct({ position: union(vector(2), vector(3)) }, "place"))), [], "Where each point of the grid goes, row by row."),
  },
  outputs: { image: [texture(), "The bent picture."] },
  config: { grid: [4, 4], edges: "Clear", selected: 5 },
  view: ["selected"],
  validate: { grid: grid => grid?.length === 2 && grid.every(n => Number.isInteger(n) && n >= 2 && n <= most), edges: choice(...edgeKinds), selected: integer({ min: 0 }) },
  execute({ inputs: { image, points }, config: { grid, edges } }) {
    if (!image || !points) return null;
    const at = pointsOf(points, image.texture, grid);
    return { image: `${at}` === `${own(image.texture, grid)}` ? image : warped(image, at, grid, edges) };
  },
  actions: {
    pull({ start, inputs, from, dx, dy, moved }) {
      const { image } = inputs, { points, i } = grabbed(inputs, start.grid, from);
      if (i < 0) return {};
      if (!dx && !dy) return { selected: i };
      const home = own(image.texture, start.grid)[i], unit = 1 / scaleOf(image.texture);
      return { selected: i, points: points.with(i, [dx, -dy].map((way, k) => moved(points[i][k], way, unit, { stops: [home[k]] }))) };
    },
    home({ config, inputs, from, data }) {
      const { points, i } = data ? { points: pointsOf(inputs.points, inputs.image.texture, config.grid), i: data.i } : grabbed(inputs, config.grid, from);
      return i < 0 ? {} : { selected: i, points: points.with(i, own(inputs.image.texture, config.grid)[i]) };
    },
    place({ config, inputs: { image }, path: [i, axis], value }) {
      if (!image) return {};
      const points = pointsOf(config.points, image.texture, config.grid);
      return { points: points.with(i, points[i].with(axis, value)) };
    },
    divide({ start, inputs: { image }, path: [axis], value }) {
      const grid = start.grid.with(axis, value), [columns, rows] = grid;
      if (!image || !start.points.length) return { grid };
      const place = surface(knotsOf(pointsOf(start.points, image.texture, start.grid), start.grid)), scale = start.grid.map((n, i) => (n - 1) / (grid[i] - 1));
      return { grid, points: Array.from({ length: columns * rows }, (_, i) => place(i % columns * scale[0], floor(i / columns) * scale[1])) };
    },
  },
  display(context) {
    const { ports, output, config: { grid, selected } } = context, [columns, rows] = grid, count = columns * rows;
    const image = ports.image.value, result = output("image"), locked = ports.points.connected, given = instruments.sample(context, "points");
    const shown = image && given && (!given.length || given.length === count), points = shown && pointsOf(given, image.texture, grid);
    const scale = shown && scaleOf(image.texture), spot = ([x, y]) => [center[0] + x * scale, center[1] - y * scale];
    const pins = points && pinsOf(points, image.texture);
    const [w, h] = shown ? [image.texture.width, image.texture.height].map(n => max(1, n * scale)) : [];
    const gaps = shown && [w / (columns - 1), h / (rows - 1)], gap = shown && max(12, min(...gaps)), r = min(5.5, gap / 4), chosen = min(selected, count - 1);
    const area = gp.div().absolute().inset(0).onDrag(ui.action("pull"));
    const home = shown && !locked && spot(own(image.texture, grid)[chosen]), away = home && hypot(...home.map((n, i) => n - pins[chosen][i])) > r + 10;
    const back = away && pins.every(at => hypot(at[0] - home[0], at[1] - home[1]) > 9);
    const panel = instruments.picturePanel(null, {
      ...face, note: shown ? "" : "—", of: result,
      paint(p) {
        if (!shown) return;
        const place = surface(knotsOf(points, grid)), { amber, ivory } = instruments, frame = [center[0] - w / 2, center[1] - h / 2, w, h];
        const across = some(columns, gaps[0]), down = some(rows, gaps[1]), [stepsX, stepsY] = gaps.map(gap => max(1, min(6, floor(gap / 4))));
        p.draw.checks(...frame, 6);
        if (result) p.draw.image(result, ...frame);
        const net = [...down.map(y => line(columns, stepsX, x => spot(place(x, y)))), ...across.map(x => line(rows, stepsY, y => spot(place(x, y))))].join("");
        p.path(net, "#0b101370", 2.6);
        p.path(net, ivory + "d0", 1);
        if (away) {
          const trail = gp.trail([home, pins[chosen]]);
          p.path(trail, "#0b101390", 2.8);
          p.path(trail, amber + "b0", 1);
        }
        const seen = down.flatMap(y => across.map(x => pins[y * columns + x]));
        if (seen.length <= 64) seen.forEach(at => pin(p, at, { r, locked }));
        else {
          p.draw.path(dots(seen, r), { fill: "#0f1416" });
          p.draw.path(dots(seen, r / 2), { fill: locked ? "#98a4a8" : ivory });
        }
        if (away) {
          p.draw.circle(...home, 5, { fill: "#0b101360", stroke: "#0b1013b0", strokeWidth: 3.6 });
          p.draw.circle(...home, 5, { stroke: amber + "d0", strokeWidth: 1.3 });
        }
        pin(p, pins[chosen], { r, locked, dot: amber });
        p.draw.circle(...pins[chosen], r + 3, { stroke: "#0b1013b0", strokeWidth: 4 });
        p.draw.circle(...pins[chosen], r + 3, { stroke: amber, strokeWidth: 1.8 });
      },
      grips: shown ? [
        locked ? area.cursor("pointer") : area.cursor("grab").onRightPress(ui.action("home")),
        ...back ? [gp.div().absolute().left(home[0] - 9).top(home[1] - 9).size(18).rounded(9).hover({ bg: "#ffffff40" }).cursor("pointer").onPress(ui.action("home", { i: chosen }))] : [],
      ] : [],
    });
    return [
      instruments.mount(panel, { image: center[1] }, { image: center[1] }),
      ui.vector("points", ["X", "Y"], { path: [chosen], from: points?.[chosen]?.map(n => round(10 * n) / 10), action: "place", step: 1, unit: "px" }),
      ui.row(["Columns", "Rows"].map((label, i) => ui.number("grid", { path: [i], label, action: "divide", format: "integer", min: 2, max: most })), { gap: "joined" }),
      ui.select("edges", { options: edgeKinds }),
    ];
  },
};
