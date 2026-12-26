import { array, choice, gp, input, instruments, node, output, struct, texture, ui, union, vector, type Picture, type Size, type Vector2, type Vector3, setting, number } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { pin } from "./board.ts";
import { copies, edgeKinds, foreseeCopies, layered, scaled } from "./resample.ts";
import { shaded } from "./shading.ts";

type Points = readonly Vector2[];
type Held = readonly (Vector2 | Vector3 | { readonly position: Vector2 | Vector3 } | null)[];
const { abs, ceil, floor, hypot, max, min } = Math, { minus } = vectors;
const most = 32, across = 8;
const gridOf = ([x, y]: Vector2): Vector2 => [floor(x), floor(y)];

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
    for (var i = 0; i < 4; i++) { sum += x[i] * y[j] * knots[(cell.y + j) * i32(gemmaSettings.cells.x + 3.0) + cell.x + i]; }
  }
  return sum;
}
@vertex fn gemmaCorner(@builtin(vertex_index) index: u32) -> Corner {
  let cells = vec2i(gemmaSettings.cells);
  let steps = vec2i(gemmaSettings.steps);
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
  let t = vec2f(held - cell * steps) / gemmaSettings.steps;
  let x = blend(t.x);
  let y = blend(t.y);
  var at = mixed(cell, x, y);
  var part = vec2f(held) / vec2f(inner);
  if (out.x != 0) {
    let way = mixed(cell, slope(t.x), y);
    let long = max(length(way), 1e-3);
    at += f32(out.x) * gemmaSettings.far * way / long;
    part.x += f32(out.x) * gemmaSettings.far / long / gemmaSettings.cells.x;
  }
  if (out.y != 0) {
    let way = mixed(cell, x, slope(t.y));
    let long = max(length(way), 1e-3);
    at += f32(out.y) * gemmaSettings.far * way / long;
    part.y += f32(out.y) * gemmaSettings.far / long / gemmaSettings.cells.y;
  }
  return Corner(vec4f(vec2f(2, -2) * at / gemmaSettings.size + vec2f(-1, 1), 0, 1), part);
}`;

const code = (edges: typeof edgeKinds[number], count: number) => scaled(edges, count) + `input cells: vec2f;
input steps: vec2f;
input far: f32;
input knots: array<vec2f>;
fn draw(at: vec2f, part: vec2f) -> vec4f {
  let slopes = vec2f(length(vec2f(dpdx(part.x), dpdy(part.x))), length(vec2f(dpdx(part.y), dpdy(part.y))));${edges === "Clear" ? `
  let inside = saturate((0.5 - abs(part - 0.5)) / max(slopes, vec2f(1e-9)) + 0.5);
  return inside.x * inside.y * scaled(saturate(part), slopes);` : `
  return scaled(part, slopes);`}
}`;

const own = ({ width, height }: Size, [columns, rows]: Vector2): Points => Array.from({ length: columns * rows }, (_, i): Vector2 =>
  [width * (i % columns / (columns - 1) - 0.5), height * (0.5 - floor(i / columns) / (rows - 1))]);

function pointsOf(points: Held, size: Size, grid: Vector2): Points {
  const home = own(size, grid);
  if (!points.length) return home;
  const [columns, rows] = grid, count = columns * rows;
  if (points.length !== count) throw `A grid of ${columns} × ${rows} takes ${count} points, not ${points.length}`;
  return points.map((point, i) => {
    if (!point) return home[i];
    const [x, y] = "position" in point ? point.position : point;
    return [x, y];
  });
}

const past = ([a, b]: Vector2, [c, d]: Vector2): Vector2 => [2 * a - c, 2 * b - d];
const beyond = (line: Points) => [past(line[0], line[1]), ...line, past(line[line.length - 1], line[line.length - 2])];
function knotsOf(points: Points, [columns, rows]: Vector2) {
  const lines = Array.from({ length: rows }, (_, y) => beyond(points.slice(y * columns, (y + 1) * columns)));
  const edge = (a: Points, b: Points) => a.map((point, x) => past(point, b[x]));
  return [edge(lines[0], lines[1]), ...lines, edge(lines[rows - 1], lines[rows - 2])];
}
const blend = (t: number) => [((2 - t) * t - 1) * t, (3 * t - 5) * t * t + 2, ((4 - 3 * t) * t + 1) * t, (t - 1) * t * t].map(n => n / 2);

function surface(knots: readonly Points[]) {
  const cells = [knots[0].length - 3, knots.length - 3];
  return (u: number, v: number) => {
    const x = min(floor(u), cells[0] - 1), y = min(floor(v), cells[1] - 1), across = blend(u - x), down = blend(v - y), sum: [number, number] = [0, 0];
    for (let j = 0; j < 4; j++) for (let i = 0; i < 4; i++) {
      const weight = across[i] * down[j], knot = knots[y + j][x + i];
      sum[0] += weight * knot[0], sum[1] += weight * knot[1];
    }
    return sum;
  };
}

const finer = (line: Points) => line.slice(1, -1).flatMap((point, i, all): Points => {
  const between = (k: 0 | 1) => (9 * (point[k] + line[i + 2][k]) - line[i][k] - line[i + 3][k]) / 16;
  return i + 1 < all.length ? [point, [between(0), between(1)]] : [point];
});

function steepest(knots: readonly Points[], { width, height }: Size) {
  const lines = knots.map(finer), places = lines[0].map((_, x) => finer(lines.map(line => line[x]))), columns = places.length - 1, rows = places[0].length - 1;
  let steep = 1;
  for (let x = 0; x < columns; x++) for (let y = 0; y < rows; y++) {
    const [a, b, c] = [places[x][y], places[x + 1][y], places[x][y + 1]], u = minus(b, a), v = minus(c, a), area = abs(u[0] * v[1] - u[1] * v[0]);
    steep = max(steep, hypot(...v) * width / area / columns, hypot(...u) * height / area / rows);
  }
  return min(steep, 256);
}

function warped(image: Picture, points: Points, grid: Vector2, edges: typeof edgeKinds[number]) {
  const { width, height } = image.texture, cells = grid.map(n => n - 1), knots = knotsOf(points, grid);
  const steps = [width, height].map((n, i) => min(64, ceil(n / cells[i] / across))), inner = cells.map((n, i) => n * steps[i]);
  const images = copies(image, steepest(knots, image.texture));
  const inputs = { ...layered(images), cells, steps, far: edges === "Clear" ? 2 : 2 * (width + height), knots: knots.flat().map(([x, y]) => [width / 2 + x, height / 2 - y]) };
  return shaded(code(edges, images.length), inputs, { net, corners: 6 * (inner[0] + 2) * (inner[1] + 2) }).image;
}

const face = { width: 266, height: 182 }, frameOf = ({ texture }: Picture) => gp.fit(texture, face, 26);
const pinsOf = (points: Points, image: Picture) => points.map(frameOf(image).at).map(at => gp.within(at, face, 8));
function grabbed(image: Picture, points: Points, { x, y }: { readonly x: number; readonly y: number }) {
  const away = pinsOf(points, image).map(at => hypot(at[0] - x, at[1] - y)), near = min(...away);
  return near < 12 ? away.indexOf(near) : -1;
}
const some = (count: number, gap: number) => {
  const by = ceil(12 / gap);
  return Array.from({ length: count }, (_, i) => i).filter(i => i === count - 1 || i % by === 0 && i < count - by);
};
const dots = (spots: Points, r: number) => spots.map(([x, y]) => `M${gp.point([x - r, y])}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1 ${-2 * r} 0Z`).join("");
const line = (count: number, steps: number, place: (at: number) => Vector2) => gp.trail(Array.from({ length: steps * (count - 1) + 1 }, (_, i) => place(i / steps)));

export default node({
  name: "Mesh Warp",
  description: "Bend a picture by a grid of points that you pull",
  tags: ["bezier warp", "distort", "grid", "liquify", "puppet", "bend", "bulge", "wave", "deform", "lattice", "displace", "reshape", "flag", "perspective", "projection mapping", "curved surface"],
  accent: "#ff9d6e",
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
    <path d="M2.5 3.5C6 1.8 11 5 15.5 2.8V14.5C11 16.8 6.5 13 2.5 15Z" fill="currentColor" fill-opacity=".25"/><path d="M2.5 9.2C7 7 9 12 15.5 8.7M9 3.4C7.5 7 11.5 10 9 14.7"/><circle cx="9.4" cy="9.6" r="2" fill="currentColor" stroke="none"/>
  </svg>`,
  settings: {
    grid: setting(vector(2, { min: 2, max: most, step: 1 }), [4, 4] as Vector2),
    edges: setting(choice(...edgeKinds), "Clear"),
    selected: setting(number({ min: 0, step: 1 }), 5),
  },
  inputs: {
    image: input(texture(), null, "The picture to bend."),
    points: input(array(union(vector(2, { unit: "px" }), vector(3, { unit: "px" }), struct({ position: union(vector(2, { unit: "px" }), vector(3, { unit: "px" })) }, "place"))), [], "Where each point of the grid goes, row by row."),
  },
  outputs: { image: output(texture(), "The bent picture.") },
  types: {} as { data: { home: { readonly i: number } | undefined } },
  execute({ image, points, grid: given, edges }) {
    foreseeCopies(count => code(edges, count), { net });
    if (!image || !points) return null;
    const grid = gridOf(given), at = pointsOf(points, image.texture, grid);
    return { image: `${at}` === `${own(image.texture, grid)}` ? image : warped(image, at, grid, edges) };
  },
  actions: {
    pull({ start, from, dx, dy, moved }) {
      const { image } = start, grid = gridOf(start.grid);
      if (!image || !start.points) return {};
      const points = pointsOf(start.points, image.texture, grid), i = grabbed(image, points, from);
      if (i < 0) return {};
      if (!dx && !dy) return { selected: i };
      const home = own(image.texture, grid)[i], unit = 1 / frameOf(image).scale;
      const pulled = (way: number, k: 0 | 1) => moved(points[i][k], way, unit, { stops: [home[k]] });
      return { selected: i, points: points.with(i, [pulled(dx, 0), pulled(-dy, 1)]) };
    },
    home({ config, inputs, from, data }) {
      const { image } = inputs;
      if (!image || !inputs.points) return {};
      const grid = gridOf(config.grid), points = pointsOf(inputs.points, image.texture, grid), i = data ? data.i : grabbed(image, points, from);
      return i < 0 ? {} : { selected: i, points: points.with(i, own(image.texture, grid)[i]) };
    },
    place({ config, inputs: { image }, path, value }) {
      if (!image) return {};
      const [i, axis] = path.map(Number), points = pointsOf(config.points, image.texture, gridOf(config.grid)), [x, y] = points[i];
      return { points: points.with(i, axis ? [x, value] : [value, y]) };
    },
    divide({ start, path: [axis], value }) {
      const { image } = start, [x, y] = start.grid, grid: Vector2 = axis ? [x, value] : [value, y];
      const old = gridOf(start.grid), next = gridOf(grid), [columns, rows] = next;
      if (!image || start.points?.length !== old[0] * old[1] || old[0] === columns && old[1] === rows) return { grid };
      const place = surface(knotsOf(pointsOf(start.points, image.texture, old), old)), scale = old.map((n, i) => (n - 1) / (next[i] - 1));
      return { grid, points: Array.from({ length: columns * rows }, (_, i) => place(i % columns * scale[0], floor(i / columns) * scale[1])) };
    },
  },
  display(context) {
    const { ports, outputs, config } = context, grid = gridOf(config.grid), [columns, rows] = grid, count = columns * rows;
    const image = ports.image.value, result = outputs.image, locked = ports.points.connected, given = instruments.sample(context, "points");
    const points = image && given && (!given.length || given.length === count) ? pointsOf(given, image.texture, grid) : null;
    const frame = image && points ? frameOf(image) : null, pins = image && points ? pinsOf(points, image) : [];
    const gaps = frame ? [frame.box[2] / (columns - 1), frame.box[3] / (rows - 1)] : [12, 12], gap = max(12, min(...gaps)), r = min(5.5, gap / 4), chosen = min(floor(config.selected), count - 1);
    const [across, down] = frame ? [some(columns, gaps[0]), some(rows, gaps[1])] : [[], []], seen = down.flatMap(y => across.map(x => pins[y * columns + x]));
    const few = seen.length <= 64, whole = few && seen.length === count, hand = locked ? "pointer" : "grab";
    const area = gp.div().absolute().inset(0).cursor(!whole ? hand : locked ? "OperationNotAllowed" : "Arrow").onDrag(ui.action("pull"))
      .children(whole ? seen.map(at => instruments.grip(at, undefined, undefined, min(24, gap)).cursor(hand)) : []);
    const spare = image && frame && !locked ? frame.at(own(image.texture, grid)[chosen]) : null, home = spare && hypot(...minus(spare, pins[chosen])) > r + 10 ? spare : null;
    const back = home && pins.every(at => hypot(at[0] - home[0], at[1] - home[1]) > 9);
    const panel = instruments.picturePanel(result, {
      ...face, frame,
      paint(p) {
        if (!frame || !points) return;
        const place = surface(knotsOf(points, grid)), { amber, ivory, mint } = instruments;
        const [stepsX, stepsY] = gaps.map(gap => max(1, min(6, floor(gap / 4))));
        const net = [...down.map(y => line(columns, stepsX, x => frame.at(place(x, y)))), ...across.map(x => line(rows, stepsY, y => frame.at(place(x, y))))].join("");
        p.path(net, "#0b101370", 2.6);
        p.path(net, ivory + "d0", 1);
        if (home) p.guide(gp.trail([home, pins[chosen]]), amber + "b0", 1);
        if (few) seen.forEach(at => pin(p, at, { r, locked }));
        else {
          p.draw.path(dots(seen, r), { fill: "#0f1416" });
          p.draw.path(dots(seen, r / 2), { fill: locked ? mint : ivory });
        }
        if (home) {
          p.draw.circle(...home, 5, { fill: "#0b101360" });
          p.guide(gp.oval(home, 5), amber + "d0", 1.3);
        }
        pin(p, pins[chosen], { r, locked, dot: amber });
        p.guide(gp.oval(pins[chosen], r + 3), locked ? mint : amber, 1.8);
      },
      grips: frame ? [
        locked ? area : area.onRightPress(ui.action("home")),
        ...home && back ? [gp.div().absolute().left(home[0] - 9).top(home[1] - 9).size(18).rounded(9).hover(look => look.bg("#ffffff40")).onPress(ui.action("home", { i: chosen }))] : [],
      ] : [],
    });
    return [
      ui.ports(panel, { input: "image", output: "image" }),
      ui.vector("points", ["X", "Y"], { path: [chosen], from: points?.[chosen], action: "place", step: 1 }),
      ui.row(["Columns", "Rows"].map((label, i) => ui.number("grid", { path: [i], label, action: "divide", min: 2, max: most })), { gap: "joined" }),
      ui.select("edges"),
    ];
  },
});
