import { gp, type Picture, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import type { Pen } from "@gemma/ui";
import { crop } from "./clipping.ts";
import { centerOf, projectLine, trim, unproject, type View } from "./view.ts";

export const width = 284, height = 158;
const inner: Vector4 = [3, 3, width - 6, height - 6], margin = 12, { plus, times } = vectors;
const sides = (([x, y, w, h]) => [([px]: Vector2) => px - x, ([, py]: Vector2) => py - y, ([px]: Vector2) => x + w - px, ([, py]: Vector2) => y + h - py])(inner);

export type Sight = (a: Vector3, b: Vector3) => readonly [Vector2, Vector2] | null;
export function finder(p: Pen, camera: View | null | undefined, scene?: (sight: Sight, middle: Vector2) => void, under?: Picture) {
  p.rect(0, 0, width, height, "glass");
  if (!camera) return void p.show(null, 0, 0, width, height);
  const { scale, box: [left, top, w, h] } = gp.fit(camera.frame, { width, height }, margin), seen = ([x, y]: Vector2): Vector2 => [left + x * scale, top + y * scale];
  const sight: Sight = (a, b) => {
    const ends = projectLine(camera, a, b);
    return ends && trim(seen(ends[0]), seen(ends[1]), sides);
  };

  const side = -Math.sign(camera.eye[1]), [x, y, wide, high] = inner, corners: readonly Vector2[] = [[x, y], [x + wide, y], [x + wide, y + high], [x, y + high]];
  const rise = ([across, down]: Vector2) => [1, -1].reduce((sum, sign) => sum + sign * unproject(camera, [(across - left) / scale, (down - top) / scale], sign > 0 ? 1 : 0)[1], 0);
  const floor = side ? crop(corners, [at => side * rise(at) - 1e-9]) : [];
  if (floor.length > 2) p.path(gp.trail(floor, true), "#2b4a47");

  if (under) p.show(under, left, top, w, h);
  const step = gp.roundUp(camera.height / 8), aim = plus(camera.eye, camera.forward, camera.distance), [ox, oz] = [aim[0], aim[2]].map(n => Math.round(n / step) * step);
  let grid = "";
  for (let i = -12; i <= 12; i++) for (const ends of [
    sight([ox + i * step, 0, oz - 12 * step], [ox + i * step, 0, oz + 12 * step]), sight([ox - 12 * step, 0, oz + i * step], [ox + 12 * step, 0, oz + i * step]),
  ]) if (ends) grid += gp.trail(ends);
  if (grid) p.path(grid, { stroke: "#4d7470", width: 0.8 });

  const reach = gp.roundUp(camera.height / 5);
  (["x", "y", "z"] as const).forEach((name, i) => {
    const tip = [0, 1, 2].map(axis => axis === i ? reach : 0) as unknown as Vector3, line = sight([0, 0, 0], tip), beyond = sight(tip, times(tip, 1.3));
    if (line) p.path(line, { stroke: name, width: 1.8 });
    if (line && beyond) p.show(name.toUpperCase(), ...beyond[1], undefined, undefined, { color: name, size: 11 });
  });
  scene?.(sight, seen(centerOf(camera)));

  const [r, b] = [left + w, top + h], c = Math.min(9, w / 3, h / 3);
  p.path(`M${gp.trail(corners, true).slice(1)}M${left} ${top}V${b}H${r}V${top}Z`, "#0a1113a8");
  p.path(`M${left} ${top}H${r}V${b}H${left}Z`, { stroke: "#fffaef50", width: 0.8 });
  p.path(`M${left} ${top + c}V${top}H${left + c}M${r - c} ${top}H${r}V${top + c}M${r} ${b - c}V${b}H${r - c}M${left + c} ${b}H${left}V${b - c}`, { stroke: "bright", width: 1.6 });
}
