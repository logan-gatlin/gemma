import { createMesh, equalValues, mesh, number, readBuffer, transforms, union, vector } from "@gemma/core";
import { bounds, drawing, transform } from "@gemma/graphics";
import { positionOf } from "@gemma/motion/elements.js";
import { limit } from "./layouts.js";
import { colorWidth } from "./surface.js";

const { abs, max, min, sqrt } = Math;
const clamp = n => max(0, min(1, n));
const cross = (a, b) => [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
const mix = (from, to, share) => share ? from.map((n, i) => n + (to[i] - n) * share) : from;
const largest = value => typeof value === "number" ? abs(value) : value.reduce((most, n) => max(most, abs(n)), 0);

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
    return box && [[box[0], box[1], 0], [box[2], box[3], 0]];
  }
  if (!original.vertices) return null;
  const position = readBuffer(original, "position"), low = [0, 1, 2].map(() => Infinity), high = low.map(n => -n);
  for (let i = 0; i < position.length; i++) {
    const axis = i % 3, n = position[i];
    if (n < low[axis]) low[axis] = n;
    if (n > high[axis]) high[axis] = n;
  }
  return [low, high];
}

export const holds = ["Origin", "Middle", "Base"];
export function anchorOf(original, held) {
  const box = held === "Origin" ? null : boxOf(original);
  if (!box) return [0, 0, 0];
  const [low, high] = box, middle = low.map((n, axis) => (n + high[axis]) / 2);
  return held === "Base" ? [middle[0], low[1], middle[2]] : middle;
}

const smooth = n => n <= 0 || n >= 1 ? n : n * n * (3 - 2 * n);
export function shareOf(amount, { ease, pose }) {
  const eased = ease === "Smooth" ? smooth(amount) : amount;
  return pose === "0" ? 1 - eased : eased;
}

export function poseOf({ move, turn, scale }, share) {
  const part = (value, rest) => typeof value === "number" ? rest + (value - rest) * share : value.map(n => rest + (n - rest) * share);
  return transforms.from({ position: part(move, 0), rotation: part(turn, 0), scale: part(scale, 1) });
}

const reaches = new WeakMap();
function reachOf(elements) {
  if (!reaches.has(elements)) {
    const positions = elements.map(positionOf);
    reaches.set(elements, positions.every(Boolean) ? largest(positions.map(largest)) : null);
  }
  return reaches.get(elements);
}

const plural = (n, one, many = one + "s") => n + " " + (n === 1 ? one : many);
function faultOf({ original, elements, amount, move, scale }) {
  const { length } = elements;
  if (length > limit) return "At most " + limit.toLocaleString("en");
  if (Array.isArray(amount) && amount.length !== length) return plural(amount.length, "amount") + " for " + plural(length, "copy", "copies");
  const reach = reachOf(elements);
  if (reach === null) return "Position missing";
  if (isMesh(original) && original.vertices / 3 * length > mostTriangles) return "Too many triangles";
  const most = 1 + largest(amount);
  if (reach + most * largest(move) > 1e30 || most * (1 + largest(scale)) > 1e15) return "Too large";
}

const grounds = new WeakMap();
function groundOf(elements) {
  if (!grounds.has(elements)) grounds.set(elements, elements.map(element => {
    const rotation = element?.rotation, turns = typeof rotation === "number" || rotation?.length === 3;
    return transforms.from({ position: positionOf(element), rotation: turns ? rotation : 0 });
  }));
  return grounds.get(elements);
}

function join({ x, y, z, origin }, pose) {
  const turn = ([a, b, c]) => [x[0] * a + y[0] * b + z[0] * c || 0, x[1] * a + y[1] * b + z[1] * c || 0, x[2] * a + y[2] * b + z[2] * c || 0];
  const [a, b, c] = turn(pose.origin);
  return { x: turn(pose.x), y: turn(pose.y), z: turn(pose.z), origin: [a + origin[0] || 0, b + origin[1] || 0, c + origin[2] || 0] };
}

function place({ original, elements, amount, color, opacity, ...settings }, config) {
  const hold = transforms.from({ position: anchorOf(original, config.held).map(n => -n) }), poses = new Map();
  const poseAt = amount => {
    if (!poses.has(amount)) {
      const share = shareOf(amount, config);
      poses.set(amount, {
        pose: transforms.join(poseOf(settings, share), hold), opacity: clamp(1 + (opacity - 1) * share),
        tint: color ? clamp(share) * clamp(color[3] ?? 1) : 0,
      });
    }
    return poses.get(amount);
  };
  return groundOf(elements).map((at, i) => {
    const { pose, opacity, tint } = poseAt(typeof amount === "number" ? amount : amount[i]);
    return { at, transform: join(at, pose), opacity, tint };
  });
}

function drawCopies({ layers }, places, color) {
  const result = [];
  for (const { transform: { x, y, origin }, tint, opacity } of places) {
    if (!opacity || x[0] * y[1] === x[1] * y[0]) continue;
    const over = ([r, g, b, a]) => [...mix([r, g, b], color, tint), a * opacity];
    const paint = value => !tint && opacity === 1 ? value : Array.isArray(value) ? over(value)
      : { ...value, stops: value.stops.map(([at, ...rest]) => [at, ...over(rest)]) };
    for (const { path, fill, stroke } of transform({ layers }, [x[0], x[1], y[0], y[1], origin[0], origin[1]]).layers)
      result.push({ path, ...(fill && { fill: paint(fill) }), ...(stroke && { stroke: { ...stroke, paint: paint(stroke.paint) } }) });
  }
  return { layers: result };
}

export function painter(original, color) {
  const size = colorWidth(original), own = size && readBuffer(original, "color");
  return ({ tint, opacity }, vertex) => {
    const [r, g, b, a = 1] = own ? own.subarray(size * vertex, size * (vertex + 1)) : [1, 1, 1];
    return [...mix([r, g, b], color, tint), a * opacity];
  };
}

function meshCopies(original, places, color) {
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
  places.forEach(({ tint, opacity }, k) => {
    copy.fill(k, count * k, count * (k + 1));
    const given = own && read(maps[k]);
    for (let i = 0; i < count; i++) {
      const to = 4 * (count * k + i);
      if (own) for (let c = 0; c < own; c++) paint[to + c] = given[own * i + c];
      if (tint) for (let c = 0; c < 3; c++) paint[to + c] += (color[c] - paint[to + c]) * tint;
      paint[to + 3] *= opacity;
    }
  });
  return columns;
}

function drawn(entry) {
  if (!entry.drawn && isMesh(entry.result)) try { readBuffer(entry.result, "copy"); } catch { return false; }
  return entry.drawn = true;
}

function kept(build) {
  const known = new WeakMap();
  return (values, config) => {
    const { original, elements, amount, move, turn, scale, color, opacity } = values, { held, pose, ease } = config;
    const key = [held, pose, ease, opacity, move, turn, scale, color, amount, elements], recent = known.get(original) ?? [];
    const last = recent.find(entry => key.every((part, i) => equalValues(entry.key[i], part)));
    const entry = last && drawn(last) ? last : { key, result: build(values, config) };
    if (entry !== recent[0]) known.set(original, [entry, ...recent.filter(other => other !== last)].slice(0, 2));
    return entry.result;
  };
}

export const arrangeCopies = kept((values, config) => {
  const fault = faultOf(values);
  return fault ? { fault } : { places: place(values, config) };
});

export const makeCopies = kept((values, config) => {
  const { original, elements, color } = values;
  if (faultOf(values)) return null;
  if (!isMesh(original)) return drawCopies(original, place(values, config), color);
  return createMesh({ ...original.mesh, ...added }, () => meshCopies(original, place(values, config), color), original.vertices * elements.length);
});
