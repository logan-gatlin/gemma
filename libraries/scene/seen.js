import { levelFor } from "./coarse.js";

const { abs, hypot, max, min } = Math, margin = 1.02, sides = [[0, 1], [0, -1], [1, 1], [1, -1], [3, 0]];

const planesOf = matrix => sides.map(([row, sign]) => [0, 4, 8, 12].map(at => margin * matrix[at + 3] + sign * matrix[at + row]));
const isOut = (planes, rooms, at) => planes.some(([x, y, z, w]) =>
  x * rooms[at] + y * rooms[at + 1] + z * rooms[at + 2] + w + abs(x) * rooms[at + 3] + abs(y) * rooms[at + 4] + abs(z) * rooms[at + 5] < 0);

function nearestOf([, , , a, , , , b, , , , c, , , , d], rooms, picks, from) {
  let near = Infinity;
  for (let i = from; i < picks.length; i++) {
    const at = 6 * picks[i];
    near = min(near, a * rooms[at] + b * rooms[at + 1] + c * rooms[at + 2] + d - abs(a) * rooms[at + 3] - abs(b) * rooms[at + 4] - abs(c) * rooms[at + 5]);
  }
  return max(0, near);
}

export function seenIn({ parts, rooms }, views) {
  const picks = [], runs = new Map(parts.map(part => [part, []]));
  for (const { values, points } of views) {
    const planes = planesOf(values), point = 2 / (points * hypot(values[0], values[4], values[8]));
    for (const part of parts) {
      const { first, instances, copies, guessed } = part, from = picks.length;
      for (let i = first; i < first + instances / copies; i++) if (guessed || !isOut(planes, rooms, 6 * i)) picks.push(i);
      const many = picks.length - from;
      runs.get(part).push([from, many, points && part.levels && many ? levelFor(part, point * nearestOf(values, rooms, picks, from)) : 0]);
    }
  }
  return { picks: Uint32Array.from(picks), runs };
}
