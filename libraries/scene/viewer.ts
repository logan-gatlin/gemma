import { gp, instruments, ui, type Face, type Hand, type Mesh, type Numbers, type Port, type Tools, type Vector2, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { allOf } from "./moved.ts";
import { behind, counts, orbit, scaleBar, shade } from "./orbit.ts";
import { surfacePoints } from "./surface.ts";

export type Dimension = "width" | "height" | "depth";
export interface Pull { readonly key: Dimension; readonly way: Vector2; readonly unit: number }
type Context = Face<Readonly<Record<Dimension, number>> & { readonly view: Vector2 }, Readonly<Record<Dimension, Port<number>>>>;
type Spot = NonNullable<ReturnType<ReturnType<typeof surfacePoints>>>;
interface Viewing { readonly mesh: Mesh | null; readonly flat: boolean; effective(read: (key: Dimension) => number | null): readonly (number | null)[] }
const width = 290;
const height = 254, center: Vector2 = [width / 2, 121], jack = 72;
const { dot, plus } = vectors;

const arc = (x: number, y: number, rx: number, ry: number, from: number, to: number) => Array.from({ length: 25 }, (_, i): Vector2 => {
  const a = (from + (to - from) * i / 24) * Math.PI / 180;
  return [x + rx * Math.cos(a), y + ry * Math.sin(a)];
});
export const digits: readonly (readonly (readonly Vector2[])[])[] = [
  [arc(0, 0, 0.3, 0.5, 0, 360)],
  [[[-0.2, 0.3], [0.05, 0.5], [0.05, 0], [0.05, -0.5]]],
  [[...arc(0, 0.2, 0.29, 0.3, 160, -30), [-0.3, -0.5], [0, -0.5], [0.32, -0.5]]],
  [arc(-0.02, 0.24, 0.27, 0.26, 150, -90), arc(-0.02, -0.24, 0.3, 0.26, 90, -150)],
  [[[0.12, -0.5], [0.12, 0], [0.12, 0.5], [-0.32, -0.18], [0, -0.18], [0.34, -0.18]]],
  [[[0.26, 0.5], [-0.2, 0.5], [-0.24, 0.08], ...arc(-0.02, -0.18, 0.3, 0.32, 125, -145)]],
  [[[0.17, 0.5], [-0.12, 0.16], ...arc(0, -0.2, 0.29, 0.3, 160, -200)]],
  [[[-0.28, 0.5], [0, 0.5], [0.28, 0.5], [0.08, 0.05], [-0.1, -0.5]]],
  [arc(0, 0.26, 0.23, 0.24, -90, 270), arc(0, -0.24, 0.29, 0.26, 90, 450)],
  [[[-0.17, -0.5], [0.12, -0.16], ...arc(0, 0.2, 0.29, 0.3, -20, -380)]],
];

export function viewer(context: Context, { mesh, flat, effective }: Viewing) {
  const { config } = context;
  const sizes = effective(key => instruments.sample(context, key)).map(n => Math.max(0, n ?? 0));
  const { right, up, toward, look } = orbit(config.view);

  const saved = effective(key => config[key]);
  const reach = Math.hypot(...sizes.map((n, axis) => Math.max(n, saved[axis] ?? 0))) / 2 || 1;
  const need = 2 ** (Math.ceil(Math.log2(Math.max(1e-15, reach)) * 2) / 2), scale = 105 / instruments.travel("reach", context.keep(need, reach => reach >= need));
  const handles: { readonly point: Vector2; readonly w: number; readonly h: number; readonly locked: boolean; readonly data: Pull }[] = [];
  const place = (p: Numbers): Vector2 => [center[0] + scale * dot(p, right), center[1] - scale * dot(p, up)];

  const { low, ivory, amber, mint } = instruments;
  const gauges = mesh ? [0, 1, 2].slice(0, flat ? 2 : 3).map(measure).filter(gauge => !!gauge) : [];
  function measure(axis: number) {
    const dir: Vector2 = [right[axis], -up[axis]], norm = Math.hypot(...dir), way = vectors.times(dir, 1 / norm);
    if (norm < 0.08) return;
    const [i, k] = [0, 1, 2].filter(other => other !== axis);
    const ends: [Vector2, Vector2][] = [];
    for (const a of [-1, 1]) for (const b of [-1, 1]) {
      if (a * toward[i] > 0 === b * toward[k] > 0) continue;
      const end = (sign: number) => {
        const corner = sizes.map(n => sign * n / 2);
        corner[i] = a * sizes[i] / 2;
        corner[k] = b * sizes[k] / 2;
        return place(corner);
      };
      ends.push([end(-1), end(1)]);
    }
    const [from, to] = ends.sort((a, b) => b[0][1] + b[1][1] - a[0][1] - a[1][1])[0] ?? [center, center];
    const long = Math.hypot(to[0] - from[0], to[1] - from[1]), middle: Vector2 = [(from[0] + to[0]) / 2, (from[1] + to[1]) / 2];
    let out = [way[1], -way[0]];
    if (out[0] * (middle[0] - center[0]) + out[1] * (middle[1] - center[1]) < 0) out = out.map(n => -n);
    const beside = ([x, y]: Vector2, far: number): Vector2 => [x + out[0] * far, y + out[1] * far];
    const [mx, my] = beside(middle, 21);
    const x = Math.min(width - 32, Math.max(31, mx)), y = Math.min(height - 14, Math.max(13, my));
    const key = (["width", "height", "depth"] as const)[axis];
    const locked = context.ports[key].connected;
    const color = locked ? mint : amber;
    const drag = (point: Vector2, sign: number, w: number, h: number) => handles.push({ point, w, h, locked, data: { key, way, unit: 2 * sign / (scale * norm) } });
    drag(beside(from, 7), -1, 16, 16);
    drag(beside(to, 7), 1, 16, 16);
    if (long >= 19) {
      drag([x, y], 1, 54, 18);
      if (!locked && !flat && Math.abs(toward[axis]) > 0.1) {
        const side = Math.sign(toward[axis]);
        drag(place(sizes.map((n, i) => i === axis ? n * side / 2 : 0)), side, 28, 28);
      }
    }
    return (p: Tools) => {
      const { draw, text, path } = p;
      path([[beside(from, 4), beside(from, 10)], [beside(to, 4), beside(to, 10)], [beside(from, 7), beside(to, 7)]].map(line => gp.trail(line)).join(""), low, 1);
      for (const end of [from, to]) p.bead(...beside(end, 7), 4.4, locked, amber);
      if (long < 19) return;
      draw.rect(x - 27, y - 9, 54, 18, { radius: 3, fill: instruments.glass, stroke: color });
      text("WHD"[axis], x - 22, y + 4, color, 11, "start");
      p.number(sizes[axis], { x: x - 10, y, width: 33, color: locked ? mint : ivory, size: 12, digits: 4 });
    };
  }

  const panel = instruments.face(width, height, p => {
    const { draw, path } = p;
    p.well(0, 0, width, height);
    if (!mesh) return p.note("—");
    counts(p, mesh);
    scaleBar(p, scale);
    paintMesh(mesh);
    for (const gauge of gauges) gauge(p);

    function paintMesh(mesh: Mesh) {
      const { faces, vertices } = about(mesh), [position, normal] = allOf(mesh, ["position", "normal"]);
      const n = Math.round(Math.sqrt(vertices / 6 / faces.length)), step = Math.ceil(n / 16);
      const ticks: number[] = [];
      for (let i = 0; i < n; i += step) ticks.push(i);
      ticks.push(n);
      const last = ticks.length - 1, fills = new Map<string, string>();
      let cells = "", edges = "";
      faces.forEach((_, index) => {
        const vertex = (column: number, row: number) => {
          const c = Math.min(column, n - 1), r = Math.min(row, n - 1);
          return 6 * (n * n * index + r * n + c) + [[0, 5], [1, 2]][column - c][row - r];
        };
        const read = (data: Float32Array, i: number): Vector3 => [data[3 * i], data[3 * i + 1], data[3 * i + 2]];
        const grid = ticks.map(column => ticks.map(row => place(read(position, vertex(column, row)))));
        const front = ticks.slice(1).map((_, c) => ticks.slice(1).map((_, r) => {
          const [a, b, d, e] = [grid[c][r], grid[c + 1][r], grid[c + 1][r + 1], grid[c][r + 1]];
          return (d[0] - a[0]) * (e[1] - b[1]) - (d[1] - a[1]) * (e[0] - b[0]) < 0;
        }));
        const shown = (c: number, r: number) => front[c]?.[r] || flat;
        for (let c = 0; c < last; c++) {
          for (let r = 0; r < last; r++) {
            if (!shown(c, r)) continue;
            const v = read(normal, vertex(ticks[c], ticks[r])), w = read(normal, vertex(ticks[c + 1], ticks[r + 1]));
            const color = front[c][r] ? shade(look(plus(v, w))) : behind;
            fills.set(color, (fills.get(color) ?? "") + gp.trail([grid[c][r], grid[c + 1][r], grid[c + 1][r + 1], grid[c][r + 1]], true));
          }
        }
        for (let i = 0; i <= last; i++) {
          for (let k = 0; k < last; k++) {
            let lines = "";
            if (shown(i, k) || shown(i - 1, k)) lines += gp.trail([grid[i][k], grid[i][k + 1]]);
            if (shown(k, i) || shown(k, i - 1)) lines += gp.trail([grid[k][i], grid[k + 1][i]]);
            if (i % last) cells += lines;
            else edges += lines;
          }
        }
      });
      for (const [color, d] of fills) draw.path(d, { fill: color, stroke: color, strokeWidth: 0.6 });
      if (cells) path(cells, mint + "48", 0.7);
      if (edges) path(edges, mint, 1.6);
      paintDigits(mesh);
    }

    function paintDigits(mesh: Mesh) {
      const find = surfacePoints(mesh), facing = (spot: Spot | null): spot is Spot => !!spot && dot(spot.normal, toward) > 0.05;
      for (const { id, size } of about(mesh).faces) {
        const tall = 0.42 * Math.min(...size);
        if (!tall) continue;
        const on = ([x, y]: Vector2) => find(id, 0.5 + x * tall / size[0], 0.5 + y * tall / size[1]);
        const frame = ([[-0.3, 0], [0.3, 0], [0, -0.5], [0, 0.5], [-0.3, -0.5], [0.3, -0.5], [0.3, 0.5], [-0.3, 0.5]] as const).map(on);
        if (!frame.every(facing)) continue;
        const [left, end, bottom, top] = frame.map(spot => place(spot.position));
        const small = Math.min(Math.hypot(end[0] - left[0], end[1] - left[1]) / 0.6, Math.hypot(top[0] - bottom[0], top[1] - bottom[1]));
        if (small < 9) continue;
        path(digits[id].map(stroke => gp.trail(stroke.map(on).filter(spot => spot !== null).map(({ position }) => place(position)))).join(""),
          ivory, Math.min(2.2, 0.6 + small * 0.05));
      }
    }
  });
  const board = gp.div().relative().sizeFull().child(panel.absolute().inset(0).onDrag(ui.action("look"), { follows: true }));
  board.children(handles.map(({ point, w, h, locked, data }) => instruments.grip(point, !locked && "resize", data, [w, h])));
  return ui.ports(ui.fixed(width, height, board), { output: "mesh", at: jack / height });
}

export const resize = ({ start, dx, dy, moved, data: { key, way, unit } }: Pick<Hand, "dx" | "dy" | "moved"> & { readonly start: Readonly<Record<Dimension, number | null>>; readonly data: Pull }) =>
  ({ [key]: moved(start[key] ?? 0, dx * way[0] + dy * way[1], unit, { min: 0 }) });
