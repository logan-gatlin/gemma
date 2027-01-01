import { gp, type Mesh, type Numbers, type Handler, type Sets, type Vector2, type Vector3 } from "@gemma/core";
import { typeOf, vectors } from "@gemma/core/internal.ts";
import { canvas, moved, steady, travel, type Pen } from "@gemma/ui";
import { handle } from "@gemma/graphics/board.ts";
import { about } from "@gemma/graphics/pass.ts";
import { allOf } from "./moved.ts";
import { behind, measures, orbit, shade, spin, type Orbit } from "./orbit.ts";
import { globeOf, surfacePoints } from "./surface.ts";

export type Dimension = "width" | "height" | "depth";
type Spot = NonNullable<ReturnType<ReturnType<typeof surfacePoints>>>;
const width = 290;
const height = 254, center: Vector2 = [width / 2, 121];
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

export function viewer(node: Orbit, mesh: Mesh | null | undefined, flat: boolean, dimensions: readonly (number | null)[]) {
  const sizes = dimensions.map(n => Math.max(0, n ?? 0)), { right, up, toward, look } = orbit(node.view);
  const reach = Math.hypot(...sizes) / 2 || 1;
  const need = 2 ** (Math.ceil(Math.log2(Math.max(1e-15, reach)) * 2) / 2), scale = 105 / travel("reach", steady(need, old => old >= need));
  const place = (p: Numbers): Vector2 => [center[0] + scale * dot(p, right), center[1] - scale * dot(p, up)];
  const occupied: Vector2[] = [];
  function measure(p: Pen, axis: number) {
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
    const [mx, my] = beside(middle, 24);
    const x = Math.min(width - 32, Math.max(31, mx)), y = Math.min(height - 33, Math.max(13, my));
    const key = (["width", "height", "depth"] as const)[axis];
    const color = typeOf(key) ? "cable" : "hand";
    const drag = (side: number): Handler | Sets => typeOf(key) ? { [key]: sizes[axis] } : ({ dx, dy }) => ({ [key]: moved(sizes[axis], dx * way[0] + dy * way[1], 2 * side / (scale * norm), { min: 0 }) });
    if (!flat && long >= 19 && !typeOf(key) && Math.abs(toward[axis]) > 0.1) {
      const side = Math.sign(toward[axis]);
      p.circle(...place(sizes.map((n, i) => i === axis ? n * side / 2 : 0)), 14, { onDrag: drag(side), cursor: "grab" });
    }
    const a = beside(from, 10), b = beside(to, 10);
    p.path([a, b], { stroke: "quiet", width: 1 });
    for (const [i, end] of [a, b].entries()) {
      if (occupied.some(at => Math.hypot(...vectors.minus(end, at)) < 16)) continue;
      occupied.push(end);
      const onDrag = drag(i ? 1 : -1);
      handle(p, end, { r: 5.6, hitRadius: 10, dot: "hand", port: key, onDrag });
    }
    if (long < 32 || occupied.some(([u, v]) => Math.abs(x - u) < 35 && Math.abs(y - v) < 16)) return;
    occupied.push([x, y]);
    p.rect(x - 27, y - 10, 54, 20, { radius: 3, fill: "#101c20", stroke: color });
    p.show("WHD"[axis], x - 24, y - 10, 12, 20, { color, size: 11 });
    p.show(sizes[axis], x - 10, y - 10, 33, 20, { color: "bright", size: 12, align: "end" });
    p.rect(x - 27, y - 10, 54, 20, { onDrag: drag(1), cursor: "grab" });
  }

  return canvas(width, height, p => {
    p.rect(0, 0, width, height, { fill: "glass", onDrag: spin(node), cursor: "grab" });
    if (!mesh) return void p.show(null, 0, 0, width, height);
    paintMesh(mesh);
    measures(p, width, height, scale, mesh);
    for (const axis of flat ? [0, 1] : [0, 1, 2]) measure(p, axis);

    function paintMesh(mesh: Mesh) {
      const { faces, vertices } = about(mesh), [position, normal] = allOf(mesh, ["position", "normal"]);
      const globe = globeOf(mesh), patches = globe ? 6 : faces.length, n = Math.round(Math.sqrt(vertices / 6 / patches)), step = Math.ceil(n / 16);
      const ticks: number[] = [];
      for (let i = 0; i < n; i += step) ticks.push(i);
      ticks.push(n);
      const last = ticks.length - 1, fills = new Map<string, string>();
      let cells = "", edges = "";
      for (let index = 0; index < patches; index++) {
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
            if (i % last || globe) cells += lines;
            else edges += lines;
          }
        }
      }
      for (const [color, d] of fills) p.path(d, { fill: color, stroke: color, width: 0.6 });
      if (cells) p.path(cells, { stroke: "cable", width: 0.7, opacity: 0.28 });
      if (edges) p.path(edges, { stroke: "cable", width: 1.6 });
      paintDigits(mesh);
    }

    function paintDigits(mesh: Mesh) {
      const find = surfacePoints(mesh), facing = (spot: Spot | null): spot is Spot => !!spot && dot(spot.normal, toward) > 0.05;
      for (const { id, size } of about(mesh).faces) {
        const tall = (globeOf(mesh) ? 0.16 : 0.42) * Math.min(...size);
        if (!tall) continue;
        const on = ([x, y]: Vector2) => find(id, 0.5 + x * tall / size[0], 0.5 + y * tall / size[1]);
        const frame = ([[-0.3, 0], [0.3, 0], [0, -0.5], [0, 0.5], [-0.3, -0.5], [0.3, -0.5], [0.3, 0.5], [-0.3, 0.5]] as const).map(on);
        if (!frame.every(facing)) continue;
        const [left, end, bottom, top] = frame.map(spot => place(spot.position));
        const small = Math.min(Math.hypot(end[0] - left[0], end[1] - left[1]) / 0.6, Math.hypot(top[0] - bottom[0], top[1] - bottom[1]));
        if (small < 9) continue;
        p.path(digits[id].map(stroke => gp.trail(stroke.map(on).filter(spot => spot !== null).map(({ position }) => place(position)))).join(""),
          { stroke: "bright", width: Math.min(2.2, 0.6 + small * 0.05) });
      }
    }
  }).ports({ output: "mesh" });
}
