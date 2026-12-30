import { all, gp, type Picture, type Pull, type Handler, type Size, type Vector2, type Vector3, type Pixels, type Range, type Step } from "@gemma/core";
import { loose, number, plugged, vectors } from "@gemma/core/internal.ts";
import { canvas, field, plate } from "@gemma/ui";
import { chosen as ringed, handle } from "./board.ts";
import { coordinates, face, pulled } from "./pins.ts";
import { copies, edgeKinds, foreseeCopies, layered, scaled } from "./resample.ts";
import { shaded } from "./shading.ts";

type Points = readonly Vector2[];
type Held = readonly (Vector2 | Vector3 | { readonly position: Vector2 | Vector3 } | null)[];
const { abs, ceil, floor, hypot, max, min } = Math, { minus } = vectors;
const most = 32, across = 8;
const countOf = (n: number) => max(2, min(most, floor(n) || 2));
const gridOf = ([x, y]: Vector2): Vector2 => [countOf(x), countOf(y)];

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
  const { width, height } = image, cells = grid.map(n => n - 1), knots = knotsOf(points, grid);
  const steps = [width, height].map((n, i) => min(64, ceil(n / cells[i] / across))), inner = cells.map((n, i) => n * steps[i]);
  const images = copies(image, steepest(knots, image));
  const inputs = { ...layered(images), cells, steps, far: edges === "Clear" ? 2 : 2 * (width + height), knots: knots.flat().map(([x, y]) => [width / 2 + x, height / 2 - y]) };
  return shaded(code(edges, images.length), inputs, { net, corners: 6 * (inner[0] + 2) * (inner[1] + 2) }).image;
}

function placed(old: Held[number] | undefined, to: Vector2) {
  if (!old) return to;
  const point = "position" in old ? old.position : old;
  const position: Vector2 | Vector3 = point.length === 3 ? [...to, point[2]] : to;
  return "position" in old ? { ...old, position } : position;
}

const some = (count: number, gap: number) => {
  const by = ceil(12 / gap);
  return Array.from({ length: count }, (_, i) => i).filter(i => i === count - 1 || i % by === 0 && i < count - by);
};
const dots = (spots: Points, r: number) => spots.map(([x, y]) => `M${gp.point([x - r, y])}a${r} ${r} 0 0 1 ${2 * r} 0a${r} ${r} 0 0 1 ${-2 * r} 0Z`).join("");
const line = (count: number, steps: number, place: (at: number) => Vector2) => gp.trail(Array.from({ length: steps * (count - 1) + 1 }, (_, i) => place(i / steps)));

type Row = {
  /** The picture to bend. */
  image: Picture | null;
  /** Where each point of the grid goes, row by row. */
  points: readonly (readonly [Pixels, Pixels] | readonly [Pixels, Pixels, Pixels] | { position: readonly [Pixels, Pixels] | readonly [Pixels, Pixels, Pixels] } | null)[] | null;
};

type Result = {
  /** The bent picture. */
  image: Picture | null;
};

export default class MeshWarp {
  static meta = {
    name: "Mesh Warp",
    description: "Bend a picture by a grid of points that you pull",
    tags: ["bezier warp", "distort", "grid", "liquify", "puppet", "bend", "bulge", "wave", "deform", "lattice", "displace", "reshape", "flag", "perspective", "projection mapping", "curved surface"],
    accent: "#ff9d6e",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round">
      <path d="M2.5 3.5C6 1.8 11 5 15.5 2.8V14.5C11 16.8 6.5 13 2.5 15Z" fill="currentColor" fill-opacity=".25"/><path d="M2.5 9.2C7 7 9 12 15.5 8.7M9 3.4C7.5 7 11.5 10 9 14.7"/><circle cx="9.4" cy="9.6" r="2" fill="currentColor" stroke="none"/>
    </svg>`,
  };
  points: readonly (readonly [Pixels, Pixels] | readonly [Pixels, Pixels, Pixels] | { position: readonly [Pixels, Pixels] | readonly [Pixels, Pixels, Pixels] })[] = [];
  grid: readonly [Range<2, 32> & Step<1>, Range<2, 32> & Step<1>] = Object.freeze([4, 4]);
  edges: "Clear" | "Held" | "Repeated" | "Mirrored" = "Clear";
  selected: Range<0> & Step<1> = 5;

  execute(given: readonly Row[]): Result[] {
    const { edges } = this, grid = gridOf(this.grid);
    foreseeCopies(count => code(edges, count), { net });
    return given.map(({ image, points }) => {
      if (!image || !points) return { image: null };
      const at = pointsOf(points, image, grid);
      return { image: `${at}` === `${own(image, grid)}` ? image : warped(image, at, grid, edges) };
    });
  }

  display({ image, points: given }: Row) {
    const { outputs, index } = all<MeshWarp>(), result = outputs[index];
    const size = this.grid, grid = gridOf(size), [columns, rows] = grid, count = columns * rows, chosen = min(floor(this.selected), count - 1), locked = plugged("points");
    const points = image && given && (!given.length || given.length === count) ? pointsOf(given, image, grid) : null;
    const replace = (i: number, to: Vector2) => ((given?.length ? given : points) as Held | null)?.with(i, placed(given?.[i], to));
    const panel = canvas(face.width, face.height, p => {
      p.rect(0, 0, face.width, face.height, "glass");
      if (!image || !points) return p.show(result?.image, 5, 5, face.width - 10, face.height - 10);
      const frame = p.show(result?.image, 26, 26, face.width - 52, face.height - 52), homes = own(image, grid);
      const pins = points.map(point => gp.within(frame.at(point), face, 13)), gaps = grid.map((n, i) => frame.box[i + 2] / (n - 1));
      const across = some(columns, gaps[0]), down = some(rows, gaps[1]), seen = down.flatMap(y => across.map(x => pins[y * columns + x]));
      const r = min(7.5, max(12, min(...gaps)) / 4), home = frame.at(homes[chosen]), away = hypot(...minus(home, pins[chosen])) > r + 10;
      const place = surface(knotsOf(points, grid)), [stepsX, stepsY] = gaps.map(gap => max(1, min(6, floor(gap / 4))));
      const net = [...down.map(y => line(columns, stepsX, x => frame.at(place(x, y)))), ...across.map(x => line(rows, stepsY, y => frame.at(place(x, y))))].join("");
      const at = ({ from }: Pull) => {
        const distances = pins.map(([x, y]) => hypot(x - from.x, y - from.y)), near = min(...distances);
        if (near < 12) return this.selected = distances.indexOf(near);
      };
      const onDrag: Handler = pull => {
        const i = at(pull);
        if (!locked && i !== undefined) return { points: pull.dx || pull.dy ? replace(i, pulled(points[i], homes[i], 1 / frame.scale, pull)) : given };
      };
      const reset: Handler = pull => {
        const i = at(pull);
        if (i !== undefined) return { points: replace(i, homes[i]) };
      };
      const ink = locked ? "cable" : "hand", onRightPress = !locked && reset;
      p.rect(4, 4, face.width - 8, face.height - 8, { onDrag, onRightPress, cursor: "grab" }, () => {
        p.path(net, { stroke: "#0b101370", width: 2.6 });
        p.path(net, { stroke: "bright", opacity: 0.85 });
        if (away && !locked) {
          p.path([home, pins[chosen]], { stroke: ink });
          p.circle(...home, 5, { fill: "#0b101360", stroke: ink, width: 1.5 });
          if (pins.every(at => hypot(...minus(at, home)) > 9)) p.circle(...home, 10, { cursor: "pointer", onPress: { points: replace(chosen, homes[chosen]) } });
        }
        const pin = (pos: Vector2, top = false) => {
          handle(p, pos, { port: "points", r, hitRadius: r, dot: top ? ink : "bright", onDrag, onRightPress });
        };
        if (seen.length <= 64) for (const pos of seen) pin(pos);
        else {
          p.path(dots(seen, r), { fill: "#0f1416", opacity: loose("points") });
          p.path(dots(seen, r / 2), { fill: locked ? "cable" : "bright" });
        }
        pin(pins[chosen], true);
        ringed(p, pins[chosen], r + 3, 1.8, "points");
      });
    });
    const divisions = canvas(face.width, 30, p => {
      for (const axis of [0, 1]) {
        const next = (value: number): Vector2 => axis ? [size[0], value] : [value, size[1]];
        const onPress: Handler = ({ value }) => {
          const changed = next(value), [w, h] = gridOf(changed);
          if (locked || !given?.length || !points || columns === w && rows === h) return { grid: changed };
          const place = surface(knotsOf(points, grid));
          return { grid: changed, points: Array.from({ length: w * h }, (_, i) => {
            const x = i % w * (columns - 1) / (w - 1), y = floor(i / w) * (rows - 1) / (h - 1);
            return placed(given[Math.round(y) * columns + Math.round(x)], place(x, y));
          }) };
        };
        p.show(axis ? "Rows" : "Columns", 136 * axis, 0, 61, 30, { size: 13 });
        p.show(size[axis], 136 * axis + 64, 0, 66, 30, { type: number({ min: 2, max: most, step: 1 }), id: "grid." + axis, onPress });
      }
    });
    const current = given?.[chosen], at = current && ("position" in current ? current.position : current);
    return plate(panel.ports({ input: "image", output: "image" }),
      coordinates("points", points?.[chosen] ?? (at && [at[0], at[1]]), to => replace(chosen, to)), divisions, field("edges", { label: "" }));
  }
}
