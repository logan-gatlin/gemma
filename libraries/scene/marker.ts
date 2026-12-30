import { transforms, type Bounds, type Mesh, type Vector3 } from "@gemma/core";
import { mesh, vector } from "@gemma/core/internal.ts";
import { fromRecord } from "@gemma/graphics/pass.ts";
import { numbersOf } from "./moved.ts";
import type { Listed } from "./places.ts";

const { cbrt, ceil, hypot, max, min, sqrt } = Math;
const [top, low, ...round]: readonly Vector3[] = [[0, 0.65, 0], [0, -0.35, 0], [0.3, 0, 0], [0, 0, -0.18], [-0.3, 0, 0], [0, 0, 0.18]];
const sides = round.flatMap((a, i) => [[top, round[(i + 3) % 4], a], [low, a, round[(i + 3) % 4]]]);
let geometry: Mesh | undefined;
export function marker(size: number) {
  geometry ??= fromRecord(mesh({ position: vector(3) }), { position: sides.flat(2) });
  return { geometry, placement: transforms.from({ scale: [size, size, size] }) };
}

export function spaceIn(box: Bounds, count: number) {
  const [a, b, c] = box.map(([low, high]) => high - low).sort((a, b) => b - a);
  return max(a / count, sqrt(a * b / count), cbrt(a * b * c / count));
}
export function spaceOf(places: Listed) {
  const position = numbersOf(places, "position"), count = position.length / 3 - 1, step = max(1, ceil(count / 1000)), gaps: number[] = [];
  for (let i = 0; i < count; i += step) {
    const at = 3 * i, gap = hypot(position[at + 3] - position[at], position[at + 4] - position[at + 1], position[at + 5] - position[at + 2]);
    if (gap) gaps.push(gap);
  }
  return gaps.sort((a, b) => a - b)[gaps.length >> 1] ?? 0;
}
export const markerBy = (...spaces: readonly number[]) => marker(0.75 * (spaces.reduce((least, space) => least && space ? min(least, space) : least || space, 0) || 100));
export const markerIn = (box: Bounds, count: number) => markerBy(spaceIn(box, count));
export const markerFor = (places: Listed) => markerBy(spaceOf(places));
