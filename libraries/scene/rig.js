import { array, createMesh, mesh, number, optional, string, struct, vector } from "@gemma/core";
import { columnOf, computeColumns } from "@gemma/graphics/pass.js";
import { moved, numbersOf as readOf } from "./moved.js";
import { boundsOf, meshBox, once } from "./surface.js";
import { rowOf, spanOf } from "./recipe.js";

const { acos, ceil, floor, max, min, sin } = Math, mostBones = 1365;
export const paths = { translation: 3, rotation: 4, scale: 3, weights: 0 }, modes = ["LINEAR", "STEP", "CUBICSPLINE"];
const names = Object.keys(paths), still = { translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1] };
const numbers = names => Object.fromEntries(names.map(name => [name, number()]));
const tables = {
  nodes: { parent: number(), way: vector(12), translation: vector(3), rotation: vector(4), scale: vector(3) },
  tracks: numbers(["animation", "node", "path", "mode", "count", "width", "times", "values"]),
  numbers: numbers(["value"]),
  bones: { node: number(), way: vector(12) },
};
const points = mesh({ position: vector(3), normal: vector(3) });
export const rigShape = struct({
  animations: array(struct({ name: string(), seconds: number(), box: array(vector(2)) })),
  nodes: mesh(tables.nodes), tracks: mesh(tables.tracks), numbers: mesh(tables.numbers),
  node: number(), points: optional(points), bones: optional(mesh(tables.bones)), targets: optional(points), weights: optional(array(number())),
}, "rig");

export const table = (kind, rows) => createMesh(tables[kind], Object.fromEntries(Object.keys(tables[kind]).map(name => [name, Float32Array.from(rows.flatMap(row => row[name]))])), rows.length);
export const numbersOf = value => createMesh(tables.numbers, { value });

const rowsOf = once(handle => {
  const columns = Object.entries(handle.mesh).map(([name, type]) => [name, type === "number" ? 0 : type.length, columnOf(handle, name)]);
  return Array.from({ length: handle.vertices }, (_, i) =>
    Object.fromEntries(columns.map(([name, width, data]) => [name, width ? Array.from(data.subarray(width * i, width * (i + 1))) : data[i]])));
});

function place([p, q, r], [x, y, z, w], [a, b, c], out, at) {
  const long = 2 / (x * x + y * y + z * z + w * w || 1), xx = x * x * long, yy = y * y * long, zz = z * z * long;
  const xy = x * y * long, xz = x * z * long, yz = y * z * long, xw = x * w * long, yw = y * w * long, zw = z * w * long;
  out[at] = a * (1 - yy - zz), out[at + 1] = a * (xy + zw), out[at + 2] = a * (xz - yw);
  out[at + 3] = b * (xy - zw), out[at + 4] = b * (1 - xx - zz), out[at + 5] = b * (yz + xw);
  out[at + 6] = c * (xz + yw), out[at + 7] = c * (yz - xw), out[at + 8] = c * (1 - xx - yy);
  out[at + 9] = p, out[at + 10] = q, out[at + 11] = r;
  return out;
}
function join(outer, o, inner, i, out, at) {
  for (let k = 0; k < 12; k += 3) {
    const a = inner[i + k], b = inner[i + k + 1], c = inner[i + k + 2];
    for (let n = 0; n < 3; n++) out[at + k + n] = outer[o + n] * a + outer[o + 3 + n] * b + outer[o + 6 + n] * c + (k === 9 ? outer[o + 9 + n] : 0);
  }
}
export const identity = place(...Object.values(still), Array(12), 0);
export const wayOf = m => [0, 4, 8, 12].flatMap(k => Array.from(m.slice(k, k + 3)));
export function nodeRow(parent, { matrix, ...given }) {
  const own = Object.fromEntries(Object.keys(still).map(name => [name, given[name] ?? still[name]]));
  return { parent, ...own, way: matrix ? wayOf(matrix) : place(own.translation, own.rotation, own.scale, Array(12), 0) };
}
const placementOf = (ways, node) => {
  const [x, y, z, origin] = [0, 3, 6, 9].map(k => Array.from(ways.subarray(12 * node + k, 12 * node + k + 3)));
  return { x, y, z, origin };
};

function turned(a, b, share) {
  let near = a.reduce((sum, n, k) => sum + n * b[k], 0);
  const side = near < 0 ? -1 : 1;
  near = min(1, near * side);
  const angle = acos(near), long = sin(angle), [u, v] = long > 1e-4 ? [sin((1 - share) * angle) / long, sin(share * angle) / long] : [1 - share, share];
  return a.map((n, k) => u * n + v * side * b[k]);
}

export function valueAt({ times, values, width, mode, path }, at) {
  const cubic = modes[mode] === "CUBICSPLINE", step = cubic ? 3 * width : width;
  const read = (i, part = cubic ? 1 : 0) => Array.from(values.subarray(i * step + part * width, i * step + (part + 1) * width));
  let low = 0, high = times.length - 1;
  if (!(at > times[0])) return read(0);
  if (at >= times[high]) return read(high);
  while (high - low > 1) {
    const middle = low + high >> 1;
    if (times[middle] <= at) low = middle;
    else high = middle;
  }
  if (modes[mode] === "STEP") return read(low);
  const long = times[high] - times[low], t = (at - times[low]) / long, a = read(low), b = read(high);
  if (!cubic) return names[path] === "rotation" ? turned(a, b, t) : a.map((n, k) => n + (b[k] - n) * t);
  const leave = read(low, 2), arrive = read(high, 0), s = t * t, c = s * t;
  return a.map((n, k) => (2 * c - 3 * s + 1) * n + (c - 2 * s + t) * long * leave[k] + (3 * s - 2 * c) * b[k] + (c - s) * long * arrive[k]);
}

const tracksOf = once(tracks => Map.groupBy(rowsOf(tracks), ({ animation }) => animation));

const nodesOf = once(nodes => ({ rows: rowsOf(nodes), way: columnOf(nodes, "way") }));

export function pose({ nodes, tracks, numbers }, animation, at) {
  const pool = columnOf(numbers, "value"), moves = new Map(), { rows, way } = nodesOf(nodes), ways = new Float64Array(12 * rows.length), own = new Float64Array(12), folds = new Map();
  for (const { node, count, times, values, ...track } of tracksOf(tracks).get(animation) ?? []) {
    if (!moves.has(node)) moves.set(node, {});
    moves.get(node)[names[track.path]] = valueAt({ ...track, times: pool.subarray(times, times + count), values: pool.subarray(values) }, at);
  }
  for (const [i, node] of rows.entries()) {
    const move = moves.get(i), given = move ? place(move.translation ?? node.translation, move.rotation ?? node.rotation, move.scale ?? node.scale, own, 0) : way;
    if (node.parent < 0) ways.set(move ? own : way.subarray(12 * i, 12 * i + 12), 12 * i);
    else join(ways, 12 * node.parent, given, move ? 0 : 12 * i, ways, 12 * i);
  }
  return {
    ways, placement: node => placementOf(ways, node), weights: node => moves.get(node)?.weights,
    bones(bones) {
      if (!folds.has(bones)) folds.set(bones, matricesOf(bones, ways));
      return folds.get(bones);
    },
  };
}

function matricesOf(bones, ways) {
  const node = columnOf(bones, "node"), way = columnOf(bones, "way"), out = new Float64Array(way.length);
  node.forEach((node, i) => node < 0 ? out.set(way.subarray(12 * i, 12 * i + 12), 12 * i) : join(ways, 12 * node, way, 12 * i, out, 12 * i));
  return out;
}

function pushed(points, targets, weights) {
  const [position, normal] = ["position", "normal"].map(name => {
    const data = columnOf(points, name), size = data.length, out = new Float32Array(new SharedArrayBuffer(4 * size)), moves = columnOf(targets, name);
    out.set(data);
    weights.forEach((weight, target) => {
      if (weight) for (let i = 0, at = target * size; i < size; i++, at++) out[i] += weight * moves[at];
    });
    return out;
  });
  return { position, normal };
}

const bending = (width, bones) => `@group(0) @binding(0) var<uniform> settings: array<vec4f, ${1 + 3 * bones}>;
${["point", "position", "normal", ...width ? ["joints", "weights"] : []].map((name, i) => `@group(0) @binding(${1 + i}) var<storage, read> ${name}: array<f32>;`).join("\n")}
@group(0) @binding(${width ? 6 : 4}) var<storage, read_write> places: array<f32>;
@group(0) @binding(${width ? 7 : 5}) var<storage, read_write> sides: array<f32>;
@compute @workgroup_size(256)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings[0].x)) { return; }
  let own = u32(point[i]);
  var place = vec3f(position[3u * own], position[3u * own + 1u], position[3u * own + 2u]);
  var side = vec3f(normal[3u * own], normal[3u * own + 1u], normal[3u * own + 2u]);
  ${width ? `var way = mat4x3f();
  for (var k = ${width}u * own; k < ${width}u * (own + 1u); k++) {
    if (weights[k] == 0) { continue; }
    let at = 1u + 3u * u32(joints[k]);
    let a = settings[at];
    let b = settings[at + 1u];
    let c = settings[at + 2u];
    way += weights[k] * mat4x3f(a.xyz, vec3f(a.w, b.xy), vec3f(b.zw, c.x), c.yzw);
  }
  place = way * vec4f(place, 1);
  side = way * vec4f(side, 0);` : ""}
  let long = length(side);
  side /= select(1.0, long, long > 0);
  for (var k = 0u; k < 3u; k++) {
    places[3u * i + k] = place[k];
    sides[3u * i + k] = side[k];
  }
}`;
const codes = new Map();
function codeOf(width, bones) {
  const key = width + " " + bones;
  return codes.get(key) ?? codes.set(key, bending(width, bones)).get(key);
}

function bent(geometry, points, body, matrices = []) {
  const count = geometry.vertices, held = matrices.length ? [columnOf(points, "joints"), columnOf(points, "weights")] : [];
  const numbers = new Float32Array(4 + matrices.length);
  numbers[0] = count;
  numbers.set(matrices, 4);
  const { places: position, sides: normal } = computeColumns({
    code: codeOf(held.length && held[0].length / points.vertices, matrices.length / 12), groups: ceil(count / 256), numbers,
    tables: [columnOf(geometry, "point"), body.position, body.normal, ...held], columns: { places: 3 * count, sides: 3 * count },
  });
  return { position, normal };
}

const [touched, held] = [0, 0.05].map(least => once(points => {
  const position = columnOf(points, "position"), joints = columnOf(points, "joints"), weights = columnOf(points, "weights"), boxes = new Map();
  const width = joints.length / points.vertices;
  joints.forEach((joint, k) => {
    if (!(weights[k] > least)) return;
    const box = boxes.get(joint) ?? boxes.set(joint, [0, 1, 2].map(() => [Infinity, -Infinity])).get(joint), at = 3 * floor(k / width);
    for (let axis = 0; axis < 3; axis++) {
      const n = position[at + axis];
      if (n < box[axis][0]) box[axis][0] = n;
      if (n > box[axis][1]) box[axis][1] = n;
    }
  });
  return boxes;
}));
const around = boxes => [0, 1, 2].map(axis => [min(...boxes.map(box => box[axis][0])), max(...boxes.map(box => box[axis][1]))]);

const reaches = once(targets => {
  const position = columnOf(targets, "position");
  return size => Array.from({ length: position.length / size }, (_, i) => boundsOf(position.subarray(i * size, (i + 1) * size)));
});
function swollen(box, { points, targets }, weights) {
  if (!targets) return box;
  const moves = reaches(targets)(3 * points.vertices);
  return box.map((side, axis) => side.map((n, end) => n + weights.reduce((sum, weight, i) => sum + weight * moves[i][axis][weight < 0 ? 1 - end : end], 0)));
}
const boneBox = (reach, rig, weights, matrices) =>
  around([...reach(rig.points)].map(([joint, box]) => spanOf(swollen(box, rig, weights), rowOf(placementOf(matrices, joint)))));

export function posed({ geometry, rig }, { placement, weights, bones: bend }) {
  const { node, points, bones, targets } = rig;
  if (!points) return { geometry, placement: placement(node) };
  if (bones?.vertices > mostBones) throw `A figure can have at most ${mostBones.toLocaleString("en")} bones`;
  const swells = weights(node) ?? rig.weights, matrices = bones && bend(bones);
  const body = targets ? pushed(points, targets, swells) : { position: columnOf(points, "position"), normal: columnOf(points, "normal") };
  const box = bones ? boneBox(touched, rig, swells, matrices) : boundsOf(body.position);
  return {
    geometry: moved(geometry, () => bent(geometry, points, body, matrices), { box, closed: geometry.closed }),
    ...(!bones && { placement: placement(node) }),
  };
}

export function stood(still, pose) {
  const { geometry, ...rest } = posed(still, pose);
  if (geometry === still.geometry) return { geometry, ...rest };
  const columns = Object.fromEntries(Object.keys(geometry.mesh).map(name => [name, readOf(geometry, name)]));
  return { geometry: createMesh(geometry.mesh, columns, geometry.vertices, geometry.faces, { box: boundsOf(columns.position), closed: geometry.closed }), ...rest };
}

const steps = 24;
export const roomOf = ({ geometry, rig }, poses) => around(poses.map(({ placement, weights, bones: bend }) => {
  const { node, points, bones, targets } = rig, swells = weights(node) ?? rig.weights;
  if (bones) return boneBox(held, rig, swells, bend(bones));
  return spanOf(targets ? boundsOf(pushed(points, targets, swells).position) : meshBox(geometry), rowOf(placement(node)));
}));
export const posesOf = (rig, animation, seconds) => Array.from({ length: steps }, (_, i) => pose(rig, animation, seconds * i / (steps - 1)));
