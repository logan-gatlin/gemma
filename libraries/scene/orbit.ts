import { gp, transforms, type Mesh, type Numbers, type Handler, type Pull, type Vector2, type Vector3 } from "@gemma/core";
import { plural, vectors } from "@gemma/core/internal.ts";
import { moved, roundUp, type Pen } from "@gemma/ui";
import { about } from "@gemma/graphics/pass.ts";

export type Eye = ReturnType<typeof orbit>;
const { abs, hypot, max, round } = Math, { dot } = vectors;

export const home: Vector2 = Object.freeze([32, 24]);
export interface Orbit { view: Vector2 }

export function orbit([around, above]: Vector2) {
  const { x: right, y: up, z: toward } = transforms.from({ rotation: [-above, around, 0] });
  return { right, up, toward, look: (v: Vector3): Vector3 => [dot(v, right), dot(v, up), dot(v, toward)] };
}

export const front = orbit([0, 0]);

export const light: Vector3 = [-0.4, 0.75, 0.53];
export const axisGlow = ["#ff7a66", "#5fdc92", "#6fb4ff"] as const;
export const behind = "#1d3435";
export function shade(way: Numbers) {
  const lit = dot(way, light) / (hypot(...way) || 1);
  return gp.blend("#1a4742", "#5fb9a2", max(0, round(20 * (0.35 + 0.65 * lit)) / 20));
}

export function spin(node: Orbit): Handler {
  const turn = spun(node.view);
  return pull => { node.view = turn(pull); };
}

export function spun(view: Vector2) {
  const [around, above] = view;
  return ({ dx, dy, shift }: Pull): Vector2 => {
    if (!dx && !dy) return view;
    const pace = 0.6, turn = around - dx * pace;
    const next: Vector2 = [moved(around - 360 * round(turn / 360), -dx, pace), moved(above, dy, pace, { min: -90, max: 90 })];
    return !shift && next.every((n, i) => abs(n - home[i]) < 4) ? home : next;
  };
}

export function measures(p: Pen, width: number, height: number, scale?: number, mesh?: Mesh | null, color = "#b1c4c4") {
  if (scale) {
    const length = roundUp(20 / scale);
    p.path(`M12 ${height - 16}v5h${gp.round(length * scale)}v-5`, { stroke: color, width: 1.4 });
    p.show(length, 12, height - 34, 72, 17, { color, size: 11, align: "start" });
  }
  if (!mesh) return;
  const { vertices, faces } = about(mesh);
  p.show(`${plural(vertices / 3, "triangle")}, ${plural(faces.length, "face")}`, 86, height - 24, width - 98, 20, { color, size: 11, align: "end" });
}
