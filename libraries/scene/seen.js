const { abs } = Math, margin = 1.02, sides = [[0, 1], [0, -1], [1, 1], [1, -1], [3, 0]];

const planesOf = matrix => sides.map(([row, sign]) => [0, 4, 8, 12].map(at => margin * matrix[at + 3] + sign * matrix[at + row]));
const isOut = (planes, rooms, at) => planes.some(([x, y, z, w]) =>
  x * rooms[at] + y * rooms[at + 1] + z * rooms[at + 2] + w + abs(x) * rooms[at + 3] + abs(y) * rooms[at + 4] + abs(z) * rooms[at + 5] < 0);

export function seenIn({ parts, rooms }, views) {
  const picks = [], runs = new Map(parts.map(part => [part, []]));
  for (const { values } of views) {
    const planes = planesOf(values);
    for (const part of parts) {
      const { first, instances, copies, guessed } = part, from = picks.length;
      for (let i = first; i < first + instances / copies; i++) if (guessed || !isOut(planes, rooms, 6 * i)) picks.push(i);
      runs.get(part).push([from, picks.length - from]);
    }
  }
  return { picks: Uint32Array.from(picks), runs };
}
