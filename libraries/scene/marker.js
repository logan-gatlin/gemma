import { createMesh, transforms, vector } from "@gemma/core";

const [top, low, ...round] = [[0, 0.65, 0], [0, -0.35, 0], [0.3, 0, 0], [0, 0, -0.18], [-0.3, 0, 0], [0, 0, 0.18]];
const sides = round.flatMap((a, i) => [[top, round[(i + 3) % 4], a], [low, a, round[(i + 3) % 4]]]);
let geometry;
export function marker(size) {
  geometry ??= createMesh({ position: vector(3) }, { position: sides.flat(2) });
  return { geometry, placement: transforms.from({ scale: [size, size, size] }) };
}
