import type { Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { canvas, moved, roundUp, steady, travel, type Pen } from "@gemma/ui";
import { floor, project } from "./stage.ts";

export type Point = Vector2 | Vector3;
type Paint = (p: Pen, at: (v: Point) => Vector2, unit: number) => void;
export const width = 288;
const height = 176, middle: Vector2 = [width / 2, height / 2], pitch = 20;

export function shifted(point: Point, { dx, dy }: { readonly dx: number; readonly dy: number }, unit: number, solid: boolean): Point {
  const [u, v] = solid ? project([1, 0, 0]) : [1, 0], up = solid ? project([0, 1, 0])[1] : -1;
  const x = moved(point[0], dx / u, unit), y = moved(point[1], (dy - dx / u * v) / up, unit);
  return solid ? [x, y, point[2] ?? 0] : [x, y];
}
export function scope(solid: boolean, points: readonly Point[], least: number, paint: Paint) {
  const view = (v: Point): Vector2 => solid ? project(v.length === 2 ? [...v, 0] : v) : [v[0], -v[1]];
  const need = points.map(view).reduce((n, [x, y]) => Math.max(n, Math.abs(x) / (middle[0] - 16), Math.abs(y) / (middle[1] - 16)), 0);
  const square = steady(roundUp(Math.max(least, need * pitch))), unit = travel("square", square) / pitch;
  const at = (v: Point) => vectors.plus(middle, view(v), 1 / unit);
  return canvas(width, height, p => {
    p.rect(0, 0, width, height, "glass", () => {
      if (solid) floor(p, v => vectors.plus(middle, project(v), pitch), true);
      else {
        let grid = "";
        for (let x = middle[0] % pitch; x < width; x += pitch) grid += `M${x} 2V${height - 2}`;
        for (let y = middle[1] % pitch; y < height; y += pitch) grid += `M2 ${y}H${width - 2}`;
        p.path(grid, { stroke: "#2c4746", width: 0.8 });
        p.path(`M${middle[0]} 2V${height - 2}M2 ${middle[1]}H${width - 2}`, { stroke: "#4f7270", width: 1.2 });
      }
      if (points.length) p.path(`M12 ${height - 15}v4h${pitch}v-4`, { stroke: "quiet", width: 1.3 });
      if (points.length) p.show(square, 38, height - 22, 68, 17, { color: "quiet", align: "start", size: 11 });
      paint(p, at, square / pitch);
    });
  });
}
