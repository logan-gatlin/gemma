import type { Bounds, Mesh, Transform, Vector3 } from "@gemma/core";
import { number, spaces, vector, vectors } from "@gemma/core/internal.ts";
import { about } from "@gemma/graphics/pass.ts";
import { numbersOf, originOf } from "./moved.ts";
import { row } from "./on-card.ts";
import { colorWidth, globeOf } from "./surface.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { eachFrame, eachName, isFrames, type Frames, type Settled } from "./places.ts";
import type { Recipe } from "./laid.ts";

const { abs, floor, max, min, sqrt } = Math, { cross, dot, times } = vectors;
const mostTriangles = 1_000_000;
export const added = { copy: number(), color: vector(4) };

export function rowsOf(places: Settled | Frames, [a, b, c]: Vector3) {
  if (isFrames(places)) {
    const rows = new Float64Array(row * places.length);
    eachFrame(places, (i, frame) => {
      const at = row * i;
      for (let n = 0; n < 3; n++) {
        const x = rows[at + n] = frame[n], y = rows[at + 4 + n] = frame[3 + n], z = rows[at + 8 + n] = frame[6 + n];
        rows[at + 12 + n] = frame[9 + n] - x * a - y * b - z * c;
      }
      rows[at + 3] = 1;
    });
    return rows;
  }
  const rows = new Float64Array(row * places.length), { position, rotation, scale, color, opacity } = eachName(name => numbersOf(places, name));
  const way = new Float64Array(9);
  for (let i = 0; i < places.length; i++) {
    const at = row * i, k = 3 * i, u = scale[k], v = scale[k + 1], w = scale[k + 2];
    spaces.axes(rotation[k], rotation[k + 1], rotation[k + 2], way);
    for (let n = 0; n < 3; n++) {
      const x = way[n] * u, y = way[3 + n] * v, z = way[6 + n] * w;
      rows[at + n] = x;
      rows[at + 4 + n] = y;
      rows[at + 8 + n] = z;
      rows[at + 12 + n] = position[k + n] - x * a - y * b - z * c;
    }
    rows[at + 3] = opacity[i];
    for (let n = 0; n < 4; n++) rows[at + 16 + n] = color[4 * i + n];
  }
  return rows;
}

export function rowOf(transform: Transform) {
  const { x, y, z, origin } = spaces.solid(transform);
  return Float64Array.of(...x, 1, ...y, 0, ...z, 0, ...origin, 0, 0, 0, 0, 0);
}
export const still = rowOf(spaces.identity(3));

export function product(outer: Float64Array, inner: Float64Array) {
  const rows = new Float64Array(outer.length * inner.length / row);
  for (let o = 0, at = 0; o < outer.length; o += row) for (let i = 0; i < inner.length; i += row, at += row) {
    for (let n = 0; n < 3; n++) for (let k = 0; k < 16; k += 4)
      rows[at + k + n] = outer[o + n] * inner[i + k] + outer[o + 4 + n] * inner[i + k + 1] + outer[o + 8 + n] * inner[i + k + 2] + (k === 12 ? outer[o + 12 + n] : 0);
    rows[at + 3] = outer[o + 3] * inner[i + 3];
    const over = outer[o + 19], all = over + inner[i + 19] * (1 - over), share = all && over / all;
    for (let n = 16; n < 19; n++) rows[at + n] = inner[i + n] + (outer[o + n] - inner[i + n]) * share;
    rows[at + 19] = all;
  }
  return rows;
}

export function spanOf(box: Bounds | null, rows: Float64Array, position?: Float32Array): Bounds | null {
  if (!box) return null;
  const core = box.map(([low, high]) => (low + high) / 2), half = box.map(([low, high]) => (high - low) / 2);
  return three(n => {
    const [p, q, r] = core, [u, v, w] = half, range: [number, number] = [Infinity, -Infinity], ends = [0, 0];
    const visit = (see: (at: number, middle: number, reach: number) => void) => {
      for (let at = n; at < rows.length; at += row) {
        const a = rows[at], b = rows[at + 4], c = rows[at + 8], middle = a * p + b * q + c * r + rows[at + 12];
        see(at, middle, abs(a) * u + abs(b) * v + abs(c) * w);
      }
    };
    visit((at, middle, reach) => {
      if (middle - reach < range[0]) range[0] = middle - reach, ends[0] = at;
      if (middle + reach > range[1]) range[1] = middle + reach, ends[1] = at;
    });
    if (!position || !rows.length) return range;
    const snug: [number, number] = [Infinity, -Infinity], measure = (at: number) => {
      const a = rows[at], b = rows[at + 4], c = rows[at + 8], o = rows[at + 12];
      for (let i = 0; i < position.length; i += 3) {
        const near = a * position[i] + b * position[i + 1] + c * position[i + 2] + o;
        snug[0] = min(snug[0], near), snug[1] = max(snug[1], near);
      }
    };
    ends.forEach(measure);
    visit((at, middle, reach) => {
      if (middle - reach < snug[0] || middle + reach > snug[1]) measure(at);
    });
    return snug;
  });
}

export const transformAt = (rows: Float64Array, at: number): Transform<3> => {
  const read = (k: number): Vector3 => [rows[at + k], rows[at + k + 1], rows[at + k + 2]];
  return { x: read(0), y: read(4), z: read(8), origin: read(12) };
};

export function facing({ x, y, z }: Transform<3>) {
  const ways = [cross(y, z), cross(z, x), cross(x, y)] as const, mirrored = dot(x, ways[0]) < 0;
  return { mirrored, normal: mirrored ? three(i => times(ways[i], -1)) : ways };
}

export const recipes = new WeakMap<object, Recipe<Mesh>>();
export function globeStep(mesh: Mesh): number {
  const source = originOf(mesh), copies = recipes.get(source);
  return copies ? globeStep(copies.base) : globeOf(source)?.step ?? 0;
}

export function needTriangles(mesh: Mesh) {
  if (recipes.has(mesh)) checkTriangles(about(mesh).vertices);
}

function checkTriangles(total: number) {
  if (total > 3 * mostTriangles)
    throw `This needs the triangles of every copy, ${(total / 3).toLocaleString("en")} in all. At most ${mostTriangles.toLocaleString("en")} work.`;
}

export function merged({ base, laid: { rows }, each }: Pick<Recipe<Mesh>, "base" | "laid" | "each">) {
  const { mesh: kinds, vertices: count } = about(base), places = rows.length / row, total = count * places, columns: Record<string, Float32Array> = {};
  checkTriangles(total);
  const maps = Array.from({ length: places }, (_, k) => {
    const transform = transformAt(rows, row * k), { mirrored, normal } = facing(transform);
    return { transform, mirrored, position: [transform.x, transform.y, transform.z, transform.origin] as const, normal: [...normal, [0, 0, 0]] as const };
  });
  function reader(name: string, width: number) {
    const plain = numbersOf(base, name);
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
  for (const [name, spec] of Object.entries(kinds)) {
    if (name in added) continue;
    const width = spec.type === "number" ? 1 : spec.length as number, read = reader(name, width), column = columns[name] = new Float32Array(width * total);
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
  const own = colorWidth(base), read = own ? reader("color", own) : null;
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
