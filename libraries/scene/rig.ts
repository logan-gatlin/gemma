import { dense, type Gappy, type Bounds, type Mesh, type Numbers, type Points, type Table, type Transform, type ValueOf, type Vector2 } from "@gemma/core";
import { array, atMost, keysOf, memo, meshOf, number, optional, points, string, struct, vector, type Rows } from "@gemma/core/internal.ts";
import { about, awaited, computeColumns, fromRecord, type Data } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { floats } from "./dots.ts";
import { moved, numbersOf } from "./moved.ts";
import { around, boundsOf, meshBox } from "./surface.ts";
import { rowOf, spanOf } from "./recipe.ts";
import { three } from "@gemma/graphics/matrices.ts";

export type Rig = Gappy<ValueOf<typeof rigShape>>;
export type Pose = ReturnType<typeof pose>;
export type Bare = Omit<Rig, "animations">;
interface Rigged<R extends Bare = Bare> { readonly geometry: Mesh; readonly rig: R }
type Bodied = Bare & { readonly points: Points };
type Skinned = Bodied & { readonly skin: Points };
type File = Pick<Rig, "nodes" | "tracks" | "numbers">;
interface Stand { readonly translation?: Numbers; readonly rotation?: Numbers; readonly scale?: Numbers; readonly matrix?: Numbers }
interface Node extends Required<Omit<Stand, "matrix">> { readonly parent: number }
interface Channel { readonly width: number; readonly mode: number; readonly path: number }
interface Track extends Channel { readonly animation: number; readonly node: number; readonly count: number; readonly times: number; readonly values: number }
interface Body { readonly position: Data; readonly normal: Data }
type Side = [low: number, high: number];
const { acos, ceil, floor, min, sin } = Math, mostBones = 1365;
export const paths = { translation: 3, rotation: 4, scale: 3, weights: 0 }, modes = ["LINEAR", "STEP", "CUBICSPLINE"];
const names = keysOf(paths), still = { translation: [0, 0, 0], rotation: [0, 0, 0, 1], scale: [1, 1, 1] };
const tables = {
  nodes: { parent: number(), way: vector(12), translation: vector(3), rotation: vector(4), scale: vector(3) },
  tracks: { animation: number(), node: number(), path: number(), mode: number(), count: number(), width: number(), times: number(), values: number() },
  numbers: { value: number() },
  bones: { node: number(), way: vector(12) },
  skin: { joint: number(), weight: number() },
  body: { position: vector(3), normal: vector(3) },
};
export const rigShape = struct({
  animations: array(struct({ name: string(), seconds: number(), box: array(vector(2)) })),
  nodes: points(tables.nodes), tracks: points(tables.tracks), numbers: points(tables.numbers),
  node: number(), points: optional(points(tables.body)), skin: optional(points(tables.skin)), bones: optional(points(tables.bones)),
  targets: optional(points(tables.body)), weights: optional(array(number())),
}, "rig");

export const table = <K extends keyof typeof tables>(kind: K, length: number, columns: Table<ArrayLike<number>>) => fromRecord(points(tables[kind]), { length, ...columns });
export const listed = <K extends keyof typeof tables>(kind: K, rows: readonly Table<number | Numbers>[]) =>
  table(kind, rows.length, Object.fromEntries(Object.keys(tables[kind]).map(name => [name, Float64Array.from(rows.flatMap(row => row[name]))])));

const held = (table: Points, name: string) => columnOf(table, name) as Float64Array;
const rowsOf = <T,>(table: Points) => {
  const { points: kinds, length } = about(table as Points<Table<unknown>>), columns = Object.entries(kinds).map(([name, { items, length }]) => [name, items ? length as number : 0, held(table, name)] as const);
  return Array.from({ length }, (_, i) =>
    Object.fromEntries(columns.map(([name, width, data]) => [name, width ? Array.from(data.subarray(width * i, width * (i + 1))) : data[i]]))) as unknown as readonly T[];
};

function place<T extends Rows>([p, q, r]: Numbers, [x, y, z, w]: Numbers, [a, b, c]: Numbers, out: T, at: number) {
  const long = 2 / (x * x + y * y + z * z + w * w || 1), xx = x * x * long, yy = y * y * long, zz = z * z * long;
  const xy = x * y * long, xz = x * z * long, yz = y * z * long, xw = x * w * long, yw = y * w * long, zw = z * w * long;
  out[at] = a * (1 - yy - zz), out[at + 1] = a * (xy + zw), out[at + 2] = a * (xz - yw);
  out[at + 3] = b * (xy - zw), out[at + 4] = b * (1 - xx - zz), out[at + 5] = b * (yz + xw);
  out[at + 6] = c * (xz + yw), out[at + 7] = c * (yz - xw), out[at + 8] = c * (1 - xx - yy);
  out[at + 9] = p, out[at + 10] = q, out[at + 11] = r;
  return out;
}
function join(outer: Float64Array, o: number, inner: ArrayLike<number>, i: number, out: Rows, at: number) {
  for (let k = 0; k < 12; k += 3) {
    const a = inner[i + k], b = inner[i + k + 1], c = inner[i + k + 2];
    for (let n = 0; n < 3; n++) out[at + k + n] = outer[o + n] * a + outer[o + 3 + n] * b + outer[o + 6 + n] * c + (k === 9 ? outer[o + 9 + n] : 0);
  }
}
export const identity = place(still.translation, still.rotation, still.scale, Array<number>(12), 0);
export const wayOf = (m: Numbers) => [0, 4, 8, 12].flatMap(k => Array.from(m.slice(k, k + 3)));
export function nodeRow(parent: number, { matrix, ...given }: Stand) {
  const own = { translation: given.translation ?? still.translation, rotation: given.rotation ?? still.rotation, scale: given.scale ?? still.scale };
  return { parent, ...own, way: matrix ? wayOf(matrix) : place(own.translation, own.rotation, own.scale, Array<number>(12), 0) };
}
const placementOf = (ways: Float64Array, node: number): Transform<3> => {
  const at = (from: number) => three(k => ways[12 * node + from + k]);
  return { x: at(0), y: at(3), z: at(6), origin: at(9) };
};

export function turned<T extends Rows>(a: ArrayLike<number>, b: ArrayLike<number>, share: number, out: T) {
  const dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2] + a[3] * b[3], side = dot < -1e-6 ? -1 : 1, angle = acos(min(1, dot * side)), long = sin(angle);
  const u = long > 1e-4 ? sin((1 - share) * angle) / long : 1 - share, v = side * (long > 1e-4 ? sin(share * angle) / long : share);
  for (let k = 0; k < 4; k++) out[k] = u * a[k] + v * b[k];
  return out;
}

function valueAt({ times, values, width, mode, path }: Channel & { readonly times: Float64Array; readonly values: Float64Array }, at: number) {
  const cubic = modes[mode] === "CUBICSPLINE", step = cubic ? 3 * width : width;
  const read = (i: number, part = cubic ? 1 : 0) => Array.from(values.subarray(i * step + part * width, i * step + (part + 1) * width));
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
  if (!cubic) return names[path] === "rotation" ? turned(a, b, t, [0, 0, 0, 0]) : a.map((n, k) => n + (b[k] - n) * t);
  const leave = read(low, 2), arrive = read(high, 0), s = t * t, c = s * t;
  return a.map((n, k) => (2 * c - 3 * s + 1) * n + (c - 2 * s + t) * long * leave[k] + (3 * s - 2 * c) * b[k] + (c - s) * long * arrive[k]);
}

const tracksOf = memo((tracks: Points) => Map.groupBy(rowsOf<Track>(tracks), ({ animation }) => animation));

const nodesOf = memo((nodes: Points) => ({ rows: rowsOf<Node>(nodes), way: held(nodes, "way") }));

export function pose({ nodes, tracks, numbers }: File, animation: number, at: number) {
  const pool = held(numbers, "value"), moves = new Map<number, Partial<Record<keyof typeof paths, Numbers>>>(), { rows, way } = nodesOf(nodes), ways = new Float64Array(12 * rows.length), own = new Float64Array(12), folds = new Map<Points, Float64Array>();
  for (const { node, count, times, values, ...track } of tracksOf(tracks).get(animation) ?? []) {
    moves.set(node, { ...moves.get(node), [names[track.path]]: valueAt({ ...track, times: pool.subarray(times, times + count), values: pool.subarray(values) }, at) });
  }
  for (const [i, node] of rows.entries()) {
    const move = moves.get(i), given = move ? place(move.translation ?? node.translation, move.rotation ?? node.rotation, move.scale ?? node.scale, own, 0) : way;
    if (node.parent < 0) ways.set(move ? own : way.subarray(12 * i, 12 * i + 12), 12 * i);
    else join(ways, 12 * node.parent, given, move ? 0 : 12 * i, ways, 12 * i);
  }
  return {
    ways, placement: (node: number) => placementOf(ways, node), weights: (node: number) => moves.get(node)?.weights,
    bones(bones: Points) {
      let made = folds.get(bones);
      if (!made) folds.set(bones, made = matricesOf(bones, ways));
      return made;
    },
  };
}

function matricesOf(bones: Points, ways: Float64Array) {
  const node = held(bones, "node"), way = held(bones, "way"), out = new Float64Array(way.length);
  node.forEach((node, i) => node < 0 ? out.set(way.subarray(12 * i, 12 * i + 12), 12 * i) : join(ways, 12 * node, way, 12 * i, out, 12 * i));
  return out;
}

function pushed(points: Points, targets: Points, weights: Numbers) {
  const [position, normal] = ["position", "normal"].map(name => {
    const data = held(points, name), size = data.length, out = new Float32Array(new SharedArrayBuffer(4 * size)), moves = held(targets, name);
    out.set(data);
    weights.forEach((weight, target) => {
      if (weight) for (let i = 0, at = target * size; i < size; i++, at++) out[i] += weight * moves[at];
    });
    return out;
  });
  return { position, normal };
}

const bending = (width: number, bones: number) => `@group(0) @binding(0) var<uniform> settings: array<vec4f, ${1 + 3 * bones}>;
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
const codes = new Map<string, string>();
function codeOf(width: number, bones: number) {
  const key = width + " " + bones;
  let made = codes.get(key);
  if (!made) codes.set(key, made = bending(width, bones));
  return made;
}

function bent(geometry: Mesh, { points, skin }: Bodied, body: Body, matrices: Numbers | Float64Array = []) {
  const count = about(geometry).vertices, grips = skin ? ["joint", "weight"].map(name => floats(columnOf(skin, name))) : [];
  const numbers = new Float32Array(4 + matrices.length);
  numbers[0] = count;
  numbers.set(matrices, 4);
  const { places: position, sides: normal } = computeColumns({
    code: codeOf(skin ? skin.length / points.length : 0, matrices.length / 12), groups: ceil(count / 256), numbers,
    tables: [columnOf(geometry, "point"), body.position, body.normal, ...grips], columns: { places: 3 * count, sides: 3 * count },
  });
  return { position, normal };
}

const [touched, gripped] = [0, 0.05].map(least => memo((skin: Points) => memo((points: Points) => {
  const position = held(points, "position"), joints = held(skin, "joint"), weights = held(skin, "weight"), boxes = new Map<number, [Side, Side, Side]>();
  const width = skin.length / points.length;
  joints.forEach((joint, k) => {
    if (!(weights[k] > least)) return;
    const box = boxes.get(joint) ?? three((): Side => [Infinity, -Infinity]), at = 3 * floor(k / width);
    boxes.set(joint, box);
    for (let axis = 0; axis < 3; axis++) {
      const n = position[at + axis];
      if (n < box[axis][0]) box[axis][0] = n;
      if (n > box[axis][1]) box[axis][1] = n;
    }
  });
  return boxes;
})));

const reaches = memo((targets: Points) => {
  const position = held(targets, "position");
  return (size: number) => Array.from({ length: position.length / size }, (_, i) => boundsOf(position.subarray(i * size, (i + 1) * size)));
});
function swollen(box: Bounds, { points, targets }: Bodied, weights: Numbers): Bounds {
  if (!targets) return box;
  const moves = reaches(targets)(3 * points.length);
  const grown = (axis: number, end: 0 | 1) => box[axis][end] + weights.reduce((sum, weight, i) => sum + weight * moves[i][axis][weight < 0 ? 1 - end : end], 0);
  return three((axis): Vector2 => [grown(axis, 0), grown(axis, 1)]);
}
const boneBox = (reach: typeof touched, rig: Skinned, weights: Numbers, matrices: Float64Array) =>
  around([...reach(rig.skin)(rig.points)].map(([joint, box]) => spanOf(swollen(box, rig, weights), rowOf(placementOf(matrices, joint)))));

export function posed<M extends Mesh>({ geometry, rig }: Rigged & { geometry: M }, { placement, weights, bones: bend }: Pose): { readonly geometry: M; readonly placement?: Transform<3> } {
  const { node, points, skin, bones, targets } = rig;
  if (!points) return { geometry, placement: placement(node) };
  if (bones) atMost(bones.length, mostBones, "bones");
  const swells = weights(node) ?? dense(rig.weights ?? []), matrices = bones && bend(bones);
  const own = targets && pushed(points, targets, swells), body = own ?? { position: floats(held(points, "position")), normal: floats(held(points, "normal")) };
  const box = matrices && skin ? boneBox(touched, { ...rig, points, skin }, swells, matrices) ?? undefined : boundsOf(own?.position ?? held(points, "position"));
  return {
    geometry: moved(geometry, () => bent(geometry, { ...rig, points }, body, matrices), { box, closed: geometry.closed }),
    ...(!bones && { placement: placement(node) }),
  };
}

export async function stood(still: Rigged, pose: Pose) {
  const { geometry, ...rest } = posed(still, pose);
  if (geometry === still.geometry) return { geometry, ...rest };
  const { mesh: kinds, faces, closed } = about(geometry), names = Object.keys(kinds);
  await Promise.all(names.map(name => awaited(columnOf(geometry, name))));
  const columns = Object.fromEntries(names.map(name => [name, numbersOf(geometry, name)]));
  return { geometry: fromRecord(meshOf(kinds), { ...columns, faces, box: boundsOf(columns.position), closed }), ...rest };
}

const steps = 24;
export const roomOf = ({ geometry, rig }: Rigged, poses: readonly Pose[]) => around(poses.map(({ placement, weights, bones: bend }) => {
  const { node, points, skin, bones, targets } = rig, swells = weights(node) ?? dense(rig.weights ?? []);
  if (bones && points && skin) return boneBox(gripped, { ...rig, points, skin }, swells, bend(bones));
  return spanOf(targets && points ? boundsOf(pushed(points, targets, swells).position) : meshBox(geometry), rowOf(placement(node)));
})) ?? boundsOf([]);
export const posesOf = (rig: File, animation: number, seconds: number) => Array.from({ length: steps }, (_, i) => pose(rig, animation, seconds * i / (steps - 1)));
