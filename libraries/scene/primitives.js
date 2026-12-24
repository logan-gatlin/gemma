import { createSurface, gridColumns } from "./surface.js";

const sides = [
  { name: "Front", right: [1, 0, 0], up: [0, 1, 0], out: [0, 0, 1] },
  { name: "Right", right: [0, 0, -1], up: [0, 1, 0], out: [1, 0, 0] },
  { name: "Back", right: [-1, 0, 0], up: [0, 1, 0], out: [0, 0, -1] },
  { name: "Left", right: [0, 0, 1], up: [0, 1, 0], out: [-1, 0, 0] },
  { name: "Top", right: [1, 0, 0], up: [0, 0, -1], out: [0, 1, 0] },
  { name: "Bottom", right: [1, 0, 0], up: [0, 0, 1], out: [0, -1, 0] },
].map((side, id) => ({ ...side, id }));

const onCube = ({ right, up, out }, s, t) => out.map((n, k) => n + s * right[k] + t * up[k] + 0);
const corners = [[0, 0], [1, 0], [1, 1], [0, 1]];
const cubeCorners = sides.map(side => corners.map(([u, v]) => onCube(side, 2 * u - 1, 2 * v - 1).join()));
const hinges = cubeCorners.map(own => own.map((from, edge) => {
  const to = own[(edge + 1) % 4];
  for (const [face, other] of cubeCorners.entries())
    for (let k = 0; k < 4; k++) if (other[k] === to && other[(k + 1) % 4] === from) return { face, edge: k };
}));

function lines(divisions, round) {
  return Array.from({ length: divisions + 1 }, (_, i) => {
    const t = (2 * i - divisions) / divisions;
    return round && Math.abs(t) < 1 ? Math.tan(t * Math.PI / 4) : t;
  });
}

const unit = v => {
  const length = Math.sqrt(v[0] ** 2 + v[1] ** 2 + v[2] ** 2);
  return v.map(n => n / length);
};
const pointOf = (side, s, t, round) => round ? unit(onCube(side, s, t)) : onCube(side, s, t);

function remember(cache, limit, key, build) {
  const result = cache.get(key) ?? build();
  cache.delete(key);
  cache.set(key, result);
  if (cache.size > limit) cache.delete(cache.keys().next().value);
  return result;
}

const patterns = new Map();
const pattern = (shape, divisions) => remember(patterns, 8, shape + divisions, () => {
  const round = shape === "Sphere", line = lines(divisions, round);
  return gridColumns((shape === "Plane" ? sides.slice(0, 1) : sides).map(side => ({
    id: side.id, columns: divisions, rows: divisions,
    point(column, row) {
      const p = pointOf(side, line[column], line[row], round);
      return [...p, ...(round ? p : side.out)];
    },
  })));
});

function ellipsoidNormals(ball, half) {
  const longest = Math.max(...half) || 1, [a, b, c] = half.map(n => n / longest);
  const result = new Float32Array(ball.length), i = b * c, j = a * c, k = a * b;
  for (let at = 0; at < ball.length; at += 3) {
    let x = ball[at] * i, y = ball[at + 1] * j, z = ball[at + 2] * k;
    const steep = Math.sqrt(x * x + y * y + z * z);
    if (steep > 0) {
      const grow = 1 / steep;
      x *= grow;
      y *= grow;
      z *= grow;
    } else {
      x = ball[at];
      y = ball[at + 1];
      z = ball[at + 2];
    }
    result[at] = x;
    result[at + 1] = y;
    result[at + 2] = z;
  }
  return result;
}

function arc(along, out) {
  let sum = 0;
  for (let i = 0; i <= 32; i++) {
    const a = (i / 32 - 0.5) * Math.PI / 2, weight = i % 32 ? 2 + 2 * (i % 2) : 1;
    sum += weight * Math.hypot(along * Math.cos(a), out * Math.sin(a));
  }
  return sum * Math.PI / 2 / 96;
}

function build(shape, size, divisions) {
  const round = shape === "Sphere", flat = shape === "Plane", half = size.map(n => n / 2);
  const { position: whole, normal, uv, face } = pattern(shape, divisions), position = new Float32Array(whole.length);
  for (let i = 0; i < whole.length; i += 3) {
    position[i] = whole[i] * half[0];
    position[i + 1] = whole[i + 1] * half[1];
    position[i + 2] = whole[i + 2] * half[2];
  }
  const ball = half.every(n => n === half[0]);
  const reach = axis => half[axis.findIndex(n => n)];
  return {
    mesh: createSurface({ position, normal: round && !ball ? ellipsoidNormals(normal, half) : normal, uv, face }),
    faces: (flat ? sides.slice(0, 1) : sides).map(side => ({
      id: side.id,
      name: side.name,
      size: [side.right, side.up].map(axis => round ? arc(reach(axis), reach(side.out)) : 2 * reach(axis)),
      corners: corners.map(uv => ({
        uv, position: pointOf(side, 2 * uv[0] - 1, 2 * uv[1] - 1, round).map((n, k) => n * half[k]),
      })),
      neighbors: hinges[side.id].map(hinge => flat ? null : hinge),
    })),
  };
}

const recent = new Map();
export const largest = 1e30;
export function surfaceOf(shape, size, divisions) {
  if (divisions === null || size.includes(null) || Math.max(...size) > largest) return null;
  const settings = [shape, size.map(n => Math.max(0, n)), divisions];
  return remember(recent, 8, JSON.stringify(settings), () => build(...settings));
}

export const previewBox = () => surfaceOf("Box", [1, 1, 1], 1);
