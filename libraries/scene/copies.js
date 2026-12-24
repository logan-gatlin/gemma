import { createMesh, mesh, number, readBuffer, transforms, union, vector } from "@gemma/core";
import { bounds, drawing } from "@gemma/graphics";
import { drawnAt, faultOf, placesOf, standing } from "./places.js";
import { colorWidth } from "./surface.js";

const { sqrt } = Math;
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const mix = (from, to, share) => share ? from.map((n, i) => n + (to[i] - n) * share) : from;

const mostTriangles = 300_000;

export const isMesh = value => value?.mesh !== undefined;
const added = { copy: number(), color: vector(4) };

export function copiesOf(shape) {
  if (shape?.union) return union(...shape.union.map(copiesOf));
  return isMesh(shape) ? mesh({ ...shape.mesh, ...added }) : drawing();
}

const boxes = new WeakMap();
export function boxOf(original) {
  if (!boxes.has(original)) boxes.set(original, measureBox(original));
  return boxes.get(original);
}
function measureBox(original) {
  if (!isMesh(original)) {
    const box = bounds(original);
    return box && [[box[0], box[2]], [box[1], box[3]], [0, 0]];
  }
  if (!original.vertices) return null;
  const position = readBuffer(original, "position"), box = [0, 1, 2].map(() => [Infinity, -Infinity]);
  for (let i = 0; i < position.length; i++) {
    const range = box[i % 3], n = position[i];
    if (n < range[0]) range[0] = n;
    if (n > range[1]) range[1] = n;
  }
  return box;
}

export const holds = ["Origin", "Middle", "Base"];
export function anchorOf(original, held) {
  const box = held === "Origin" ? null : boxOf(original);
  if (!box) return [0, 0, 0];
  const middle = box.map(([low, high]) => (low + high) / 2);
  return held === "Base" ? middle.with(1, box[1][0]) : middle;
}

export function painter(original) {
  const size = colorWidth(original), own = size && readBuffer(original, "color");
  return ({ color, opacity }, vertex) => {
    const [r, g, b, a = 1] = own ? own.subarray(size * vertex, size * (vertex + 1)) : [1, 1, 1];
    return [...mix([r, g, b], color, color[3]), a * opacity];
  };
}

function meshCopies(original, places) {
  const count = original.vertices, total = count * places.length, columns = {};
  const size = spec => spec === "number" ? 1 : spec.length;
  const maps = places.map(({ transform }) => {
    const { x, y, z, origin } = transform, rows = [cross(y, z), cross(z, x), cross(x, y)];
    const mirrored = x[0] * rows[0][0] + x[1] * rows[0][1] + x[2] * rows[0][2] < 0;
    return { transform, mirrored, position: [x, y, z, origin], normal: [...rows.map(row => row.map(n => mirrored ? -n : n)), [0, 0, 0]] };
  });
  function reader(name, width) {
    const plain = readBuffer(original, name);
    let turned;
    return ({ mirrored }) => {
      if (!mirrored || turned) return mirrored ? turned : plain;
      turned = plain.slice();
      for (let i = width; i + 2 * width <= turned.length; i += 3 * width) for (let c = i; c < i + width; c++)
        [turned[c], turned[c + width]] = [plain[c + width], plain[c]];
      return turned;
    };
  }
  for (const [name, spec] of Object.entries(original.mesh)) {
    if (name in added) continue;
    const width = size(spec), read = reader(name, width), column = columns[name] = new Float32Array(width * total);
    const moves = width === 3 && (name === "position" || name === "normal");
    maps.forEach((map, k) => {
      const given = read(map), start = width * count * k;
      if (!moves) return column.set(given, start);
      const [x, y, z, [ox, oy, oz]] = map[name], unit = name === "normal";
      let rotation;
      for (let i = 0; i < given.length; i += 3) {
        const a = given[i], b = given[i + 1], c = given[i + 2];
        let u = a * x[0] + b * y[0] + c * z[0] + ox, v = a * x[1] + b * y[1] + c * z[1] + oy, w = a * x[2] + b * y[2] + c * z[2] + oz;
        if (unit) {
          const length = sqrt(u * u + v * v + w * w);
          if (length) u /= length, v /= length, w /= length;
          else [u, v, w] = transforms.direction(rotation ??= transforms.rotation(map.transform), [a, b, c]);
        }
        column[start + i] = u, column[start + i + 1] = v, column[start + i + 2] = w;
      }
    });
  }
  const own = colorWidth(original), read = own && reader("color", own);
  const copy = columns.copy = new Float32Array(total), paint = columns.color = new Float32Array(4 * total).fill(1);
  places.forEach(({ color, opacity }, k) => {
    copy.fill(k, count * k, count * (k + 1));
    const given = own && read(maps[k]);
    for (let i = 0; i < count; i++) {
      const to = 4 * (count * k + i);
      if (own) for (let c = 0; c < own; c++) paint[to + c] = given[own * i + c];
      if (color[3]) for (let c = 0; c < 3; c++) paint[to + c] += (color[c] - paint[to + c]) * color[3];
      paint[to + 3] *= opacity;
    }
  });
  return columns;
}

function readable(copies) {
  if (isMesh(copies)) try { readBuffer(copies, "copy"); } catch { return false; }
  return true;
}

const known = new WeakMap();
export function copied(original, elements, held) {
  const own = known.get(original) ?? known.set(original, new WeakMap()).get(original), last = own.get(elements);
  if (last?.held === held && (last.read ||= readable(last.copies))) return last;
  const given = placesOf(elements), solid = isMesh(original);
  const fault = faultOf(given) ?? (solid && original.vertices / 3 * given.length > mostTriangles ? "Too many triangles" : null);
  if (fault) return { fault };
  let places;
  const made = {
    held,
    get places() {
      if (places) return places;
      const hold = anchorOf(original, held).map(n => -n);
      return places = given.map(place => ({ at: place.position, color: place.color, opacity: place.opacity, transform: standing(place, hold) }));
    },
  };
  made.copies = solid ? createMesh({ ...original.mesh, ...added }, () => meshCopies(original, made.places), original.vertices * given.length)
    : { layers: made.places.flatMap(({ transform, color, opacity }) => drawnAt(original, transform, color, opacity)) };
  own.set(elements, made);
  return made;
}
