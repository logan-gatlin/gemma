import type { Numbers } from "@gemma/core";
import { levelFor } from "./coarse.ts";
import type { Arranged, Part } from "./things.ts";
import type { Run } from "@gemma/graphics/mesh-worker.ts";

export type Seen = ReturnType<typeof seenIn>;
type Plane = readonly [number, number, number, number];
type Matrix = Numbers | Float32Array;
const { abs, hypot, max, min } = Math, margin = 1.02, sides = [[0, 1], [0, -1], [1, 1], [1, -1], [3, 0]];

const planesOf = (matrix: Matrix) => sides.map(([row, sign]): Plane => {
  const [x, y, z, w] = [0, 4, 8, 12].map(at => margin * matrix[at + 3] + sign * matrix[at + row]);
  return [x, y, z, w];
});
const isOut = (planes: readonly Plane[], rooms: Numbers, at: number) => planes.some(([x, y, z, w]) =>
  x * rooms[at] + y * rooms[at + 1] + z * rooms[at + 2] + w + abs(x) * rooms[at + 3] + abs(y) * rooms[at + 4] + abs(z) * rooms[at + 5] < 0);

function nearestOf([, , , a, , , , b, , , , c, , , , d]: Matrix, rooms: Numbers, picks: Numbers, from: number) {
  let near = Infinity;
  for (let i = from; i < picks.length; i++) {
    const at = 6 * picks[i];
    near = min(near, a * rooms[at] + b * rooms[at + 1] + c * rooms[at + 2] + d - abs(a) * rooms[at + 3] - abs(b) * rooms[at + 4] - abs(c) * rooms[at + 5]);
  }
  return max(0, near);
}

export function seenIn({ parts, rooms }: Pick<Arranged, "parts" | "rooms">, views: readonly { readonly values: Matrix; readonly points?: number }[]) {
  const picks: number[] = [], runs = new Map(parts.map((part): [Part, Run[]] => [part, []]));
  for (const { values, points } of views) {
    const planes = planesOf(values), point = points ? 2 / (points * hypot(values[0], values[4], values[8])) : 0;
    for (const part of parts) {
      const { first, instances, copies, guessed, levels, longest = 1 } = part, from = picks.length;
      for (let i = first; i < first + instances / copies; i++) if (guessed || !isOut(planes, rooms, 6 * i)) picks.push(i);
      const many = picks.length - from;
      runs.get(part)?.push([from, many, point && levels && many ? levelFor({ levels, longest }, point * nearestOf(values, rooms, picks, from)) : 0]);
    }
  }
  return { picks: Uint32Array.from(picks), runs };
}
