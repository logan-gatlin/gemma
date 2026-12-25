import { vectors } from "@gemma/core";

const { cross, dot } = vectors;

export const flipped = rows => rows[0].map((_, i) => rows.map(row => row[i]));
export const applied = (rows, v) => rows.map(row => dot(row, v));
export const product = (a, b) => flipped(flipped(b).map(column => applied(a, column)));

export function inverse([a, b, c]) {
  const rows = [cross(b, c), cross(c, a), cross(a, b)], whole = dot(a, rows[0]);
  return flipped(rows.map(row => row.map(n => n / whole)));
}

export const xyzOf = ([x, y]) => [x / y, 1, (1 - x - y) / y];

export function toXyz(primaries, white) {
  const colors = flipped(primaries.map(xyzOf)), shares = applied(inverse(colors), xyzOf(white));
  return colors.map(row => row.map((n, i) => n * shares[i]));
}
