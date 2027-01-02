import type { Transform, Vector3 } from "@gemma/core";
import { spaces, vectors } from "@gemma/core/internal.ts";
import { three } from "@gemma/graphics/matrices.ts";

const { floor, sqrt } = Math, { cross, dot, times } = vectors;
const mostTriangles = 1_000_000;

export const transformAt = (rows: Float64Array, at: number): Transform<3> => {
  const read = (k: number): Vector3 => [rows[at + k], rows[at + k + 1], rows[at + k + 2]];
  return { x: read(0), y: read(4), z: read(8), origin: read(12) };
};

export function facing({ x, y, z }: Transform<3>) {
  const ways = [cross(y, z), cross(z, x), cross(x, y)] as const, mirrored = dot(x, ways[0]) < 0;
  return { mirrored, normal: mirrored ? three(i => times(ways[i], -1)) : ways };
}

export function checkTriangles(total: number) {
  if (total > 3 * mostTriangles)
    throw `This needs the triangles of every copy, ${(total / 3).toLocaleString("en")} in all. At most ${mostTriangles.toLocaleString("en")} work.`;
}

export function expand(rows: Float64Array, row: number, count: number, each: number, widths: Record<string, number>, source: (name: string) => Float32Array) {
  const places = rows.length / row, total = count * places, columns: Record<string, Float32Array> = {};
  checkTriangles(total);
  const maps = Array.from({ length: places }, (_, k) => {
    const transform = transformAt(rows, row * k), { mirrored, normal } = facing(transform);
    return { transform, mirrored, position: [transform.x, transform.y, transform.z, transform.origin] as const, normal: [...normal, [0, 0, 0]] as const };
  });
  function reader(name: string, width: number) {
    const plain = source(name);
    let turned: Float32Array | undefined;
    return ({ mirrored }: { readonly mirrored: boolean }) => {
      if (!mirrored) return plain;
      if (turned) return turned;
      const made = turned = plain.slice();
      for (let i = width; i + 2 * width <= made.length; i += 3 * width) for (let c = i; c < i + width; c++)
        [made[c], made[c + width]] = [plain[c + width], plain[c]];
      return made;
    };
  }
  for (const [name, width] of Object.entries(widths)) {
    if (name === "copy" || name === "color" || !width) continue;
    const read = reader(name, width), column = columns[name] = new Float32Array(width * total);
    const moves = width === 3 && (name === "position" || name === "normal");
    maps.forEach((map, k) => {
      const given = read(map), start = width * count * k;
      if (!moves) return column.set(given, start);
      const unit = name === "normal", [x, y, z, [ox, oy, oz]] = unit ? map.normal : map.position;
      let rotation: Transform<3> | undefined;
      for (let i = 0; i < given.length; i += 3) {
        const a = given[i], b = given[i + 1], c = given[i + 2];
        let u = a * x[0] + b * y[0] + c * z[0] + ox, v = a * x[1] + b * y[1] + c * z[1] + oy, w = a * x[2] + b * y[2] + c * z[2] + oz;
        if (unit) {
          const length = sqrt(u * u + v * v + w * w);
          if (length) u /= length, v /= length, w /= length;
          else [u, v, w] = spaces.direction(rotation ??= spaces.rotation<3>(map.transform), [a, b, c]);
        }
        column[start + i] = u, column[start + i + 1] = v, column[start + i + 2] = w;
      }
    });
  }
  const own = widths.color, read = own ? reader("color", own) : null;
  const copy = columns.copy = new Float32Array(total), paint = columns.color = new Float32Array(4 * total).fill(1);
  maps.forEach((map, k) => {
    copy.fill(floor(k / each), count * k, count * (k + 1));
    const given = read && read(map), share = rows[row * k + 19], opacity = rows[row * k + 3];
    for (let i = 0; i < count; i++) {
      const to = 4 * (count * k + i);
      if (given) for (let c = 0; c < own; c++) paint[to + c] = given[own * i + c];
      if (share) for (let c = 0; c < 3; c++) paint[to + c] += (rows[row * k + 16 + c] - paint[to + c]) * share;
      paint[to + 3] *= opacity;
    }
  });
  return columns;
}
