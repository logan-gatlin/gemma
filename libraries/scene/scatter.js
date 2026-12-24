import { bounds, dash, joined, outline } from "@gemma/graphics";
import { luck } from "./chance.js";
import { numbersOf, originOf } from "./moved.js";
import { sections } from "./solids.js";
import { once } from "./surface.js";
import { fits } from "./trace.js";

const { asin, atan2, hypot, max, min, PI, sqrt } = Math, curved = 16;

const closed = ({ contours }) => ({ contours: contours.filter(contour => contour.closed) });
function drawn(path, stroke) {
  const [left, bottom, right, top] = bounds(path) ?? [0, 0, 0, 0];
  return outline(dash(path, stroke.dash, stroke.offset), stroke, 1e-3 * (max(right - left, top - bottom) + stroke.width));
}
export const areasOf = once(guide => !guide.layers ? [closed(guide)] : guide.layers.flatMap(({ path, fill, stroke }) =>
  fill ? [closed(joined(path))] : stroke?.width > 0 ? [drawn(joined(path), stroke)] : []));

const cornersOf = once(guide => guide.mesh ? numbersOf(guide, "position") : Float64Array.from(areasOf(guide).flatMap(path => {
  const { x, y, caps } = sections(path, curved);
  return caps.flatMap(({ triangles }) => Array.from(triangles, point => [x[point], y[point], 0]).flat());
})));

const sumsOf = once(corners => {
  const sums = new Float64Array(corners.length / 9);
  let sum = 0;
  for (let i = 0, k = 0; i < sums.length; i++, k += 9) {
    const [a, b, c, d, e, f] = [3, 4, 5, 6, 7, 8].map(n => corners[k + n] - corners[k + n % 3]);
    const area = hypot(b * f - c * e, c * d - a * f, a * e - b * d);
    sums[i] = sum += area < Infinity ? area : 0;
  }
  return sums;
});

const lasts = new WeakMap();
function picked(corners, count, seed) {
  const last = lasts.get(corners), sums = sumsOf(corners), whole = sums.at(-1);
  if (last?.count === count && last.seed === seed) return last;
  const length = whole > 0 ? count : 0, triangle = new Uint32Array(length), second = new Float64Array(length), third = new Float64Array(length);
  for (let i = 0; i < length; i++) {
    const goal = luck(i, 0, seed) * whole, edge = sqrt(luck(i, 1, seed)), along = luck(i, 2, seed);
    let low = 0, high = sums.length - 1;
    while (low < high) {
      const middle = low + high >> 1;
      if (sums[middle] > goal) high = middle;
      else low = middle + 1;
    }
    triangle[i] = low, second[i] = edge * (1 - along), third[i] = edge * along;
  }
  const picks = { count, seed, length, triangle, second, third };
  lasts.set(corners, picks);
  return picks;
}

export function scatter(guide, { count, seed, laid, follow }) {
  if (!guide.mesh && !areasOf(guide).every(fits)) return { fault: "Too large" };
  const corners = cornersOf(guide.mesh ? originOf(guide) : guide), { length, triangle, second, third } = picked(corners, count, seed);
  const from = guide.mesh ? numbersOf(guide, "position") : corners, normal = guide.mesh && follow && numbersOf(guide, "normal");
  const position = new Float64Array(3 * length), rotation = new Float64Array(3 * length);
  for (let i = 0, k = 0; i < length; i++, k += 3) {
    const at = 9 * triangle[i], b = second[i], c = third[i], a = 1 - b - c, mix = (data, n) => a * data[at + n] + b * data[at + 3 + n] + c * data[at + 6 + n];
    const x = mix(from, 0), y = mix(from, 1), standing = laid && !guide.mesh;
    position[k] = x, position[k + 1] = standing ? 0 : y, position[k + 2] = standing ? 0 - y : mix(from, 2);
    if (!normal) continue;
    const u = mix(normal, 0), v = mix(normal, 1), w = mix(normal, 2), long = sqrt(u * u + v * v + w * w), lean = n => asin(max(-1, min(1, n / long))) * 180 / PI;
    if (!(long > 0)) continue;
    if (laid) rotation[k] = lean(w), rotation[k + 2] = atan2(0 - u, v) * 180 / PI;
    else rotation[k] = lean(0 - v), rotation[k + 1] = atan2(u, w) * 180 / PI;
  }
  return { length, position, rotation };
}
