import { createMesh, readBuffer, transforms, vector } from "@gemma/core";

const { ceil, hypot, max } = Math;
const [top, low, ...round] = [[0, 0.65, 0], [0, -0.35, 0], [0.3, 0, 0], [0, 0, -0.18], [-0.3, 0, 0], [0, 0, 0.18]];
const sides = round.flatMap((a, i) => [[top, round[(i + 3) % 4], a], [low, a, round[(i + 3) % 4]]]);
let geometry;
export function marker(size) {
  geometry ??= createMesh({ position: vector(3) }, { position: sides.flat(2) });
  return { geometry, placement: transforms.from({ scale: [size, size, size] }) };
}

export function markerFor(places) {
  const position = readBuffer(places, "position"), count = position.length / 3 - 1, step = max(1, ceil(count / 1000)), gaps = [];
  for (let i = 0; i < count; i += step) {
    const at = 3 * i, gap = hypot(position[at + 3] - position[at], position[at + 4] - position[at + 1], position[at + 5] - position[at + 2]);
    if (gap) gaps.push(gap);
  }
  return marker(0.75 * (gaps.sort((a, b) => a - b)[gaps.length >> 1] ?? 100));
}
