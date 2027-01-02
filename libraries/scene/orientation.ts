import type { Rows } from "@gemma/core/internal.ts";

const { atan2, hypot, PI } = Math;
export const upright = 1e-6;
export function anglesOf(way: ArrayLike<number>, to: Rows, at: number) {
  const level = hypot(way[5], way[8]), free = level > upright;
  to[at] = (free ? atan2(way[5], way[8]) : atan2(-way[7], way[4])) * 180 / PI;
  to[at + 1] = atan2(-way[2], level) * 180 / PI;
  to[at + 2] = free ? atan2(way[1], way[0]) * 180 / PI : 0;
}
export function axesOf(turn: ArrayLike<number>, at: number, way: Rows) {
  const x = turn[at], y = turn[at + 1], z = turn[at + 2], w = turn[at + 3];
  way[0] = 1 - 2 * (y * y + z * z), way[1] = 2 * (x * y + w * z), way[2] = 2 * (x * z - w * y);
  way[3] = 2 * (x * y - w * z), way[4] = 1 - 2 * (x * x + z * z), way[5] = 2 * (y * z + w * x);
  way[6] = 2 * (x * z + w * y), way[7] = 2 * (y * z - w * x), way[8] = 1 - 2 * (x * x + y * y);
}
