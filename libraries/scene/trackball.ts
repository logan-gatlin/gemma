import { transforms, type Pull, type Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { stand, viewOf, type View } from "./view.ts";

const { cross, dot, plus, times } = vectors;
const { atan2, cos, hypot, PI, round, sin } = Math;
const nearest = (degrees: number, near: number, period = 360) => degrees + period * round((near - degrees) / period);

function angles(x: Vector3, y: Vector3, z: Vector3, near: Vector3): Vector3 {
  const roll = hypot(x[0], x[1]) < 1e-12 ? near[2] : nearest(atan2(x[1], x[0]) * 180 / PI, near[2], 180);
  const c = cos(roll * PI / 180), s = sin(roll * PI / 180), level: Vector3 = [-s, c, 0];
  return [
    nearest(atan2(-dot(level, z), dot(level, y)) * 180 / PI, near[0]),
    nearest(atan2(-x[2], c * x[0] + s * x[1]) * 180 / PI, near[1]),
    roll,
  ];
}

export function turnBy(rotation: Vector3, across: number, down: number, radius: number, { right, up }: View) {
  const distance = hypot(across, down);
  if (!distance) return rotation;
  const axis = times(plus(times(up, across), right, down), 1 / distance);
  const c = cos(distance / radius), s = sin(distance / radius);
  const turn = (v: Vector3) => plus(plus(times(v, c), cross(axis, v), s), axis, dot(axis, v) * (1 - c));
  const { x, y, z } = transforms.from({ rotation });
  return angles(turn(x), turn(y), turn(z), rotation);
}

export function trackball(rotation: Vector3, radius: number, view = viewOf(stand)) {
  let lastX = 0, lastY = 0;
  return ({ dx, dy }: Pick<Pull, "dx" | "dy">) => {
    rotation = turnBy(rotation, dx - lastX, dy - lastY, radius, view);
    lastX = dx;
    lastY = dy;
    return rotation;
  };
}
