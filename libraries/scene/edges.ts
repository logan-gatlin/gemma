import { all, type Mesh, type Kind, type Vector3, type Range, type Step, type Degrees } from "@gemma/core";
import { atMost, memo, plugged, points, vector } from "@gemma/core/internal.ts";
import { about, drawn, fromRecord, goOn, isColumn, type Column } from "@gemma/graphics/pass.ts";
import { field, plate } from "@gemma/ui";
import { preview } from "./copies-screen.ts";
import { recipeOf } from "./copies.ts";
import { lineBounds } from "./lines.ts";
import { boxAround, originOf } from "./moved.ts";
import { most } from "./places.ts";
import { columnOf } from "./internal.ts";
import { each, positionsOnCard, run, settings, threeOf } from "./on-card.ts";
import { home } from "./orbit.ts";
import { portrait } from "./portrait.ts";
import { previewBox } from "./primitives.ts";
import { linksShape, type Lines } from "./shapes.ts";
import { guessOf, meshBox, sixOf } from "./surface.ts";

const hashing = `${settings(["count", "slots", "a", "b"])}
fn hash(key: vec3u) -> u32 {
  let n = key * vec3u(0x9e3779b1u, 0x85ebca6bu, 0xc2b2ae35u);
  var x = n.x ^ n.y ^ n.z;
  x = (x ^ (x >> 16u)) * 0x7feb352du;
  return (x ^ (x >> 15u)) & (u32(settings.slots) - 1u);
}`;
const position = `@group(0) @binding(1) var<storage, read> vertices: array<f32>;
fn point(i: u32) -> vec3f { return ${threeOf("vertices", "3u * i")}; }`;
const welding = `${hashing}
${position}
@group(0) @binding(2) var<storage, read_write> owners: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> slots: array<u32>;
@group(0) @binding(4) var<storage, read_write> places: array<f32>;
${each(`  let p = point(i);
  for (var k = 0u; k < 3u; k++) { places[3u * i + k] = p[k]; }
  let bits = bitcast<vec3u>(p);
  var slot = hash(select(bits, vec3u(0), (bits & vec3u(0x7fffffffu)) == vec3u(0)));
  loop {
    let old = atomicCompareExchangeWeak(&owners[slot], 0u, i + 1u);
    if (old.exchanged) { break; }
    if (old.old_value == 0u) { continue; }
    if (all(point(old.old_value - 1u) == p)) {
      atomicMax(&owners[slot], i + 1u);
      break;
    }
    slot = (slot + 1u) & (u32(settings.slots) - 1u);
  }
  slots[i] = slot;`, "Edges")}`;
const neighbor = `fn next(i: u32) -> u32 { return select(i + 1u, i - 2u, i % 3u == 2u); }`;
const scaled = `fn scaled(v: vec3f) -> vec3f {
  let d = abs(v);
  let size = max(d.x, max(d.y, d.z));
  return v / select(size, 1.0, size == 0);
}`;
const joining = `${hashing}
${position}
${scaled}
${neighbor}
@group(0) @binding(2) var<storage, read> owners: array<u32>;
@group(0) @binding(3) var<storage, read> slots: array<u32>;
@group(0) @binding(4) var<storage, read_write> sides: array<atomic<u32>>;
@group(0) @binding(5) var<storage, read_write> keys: array<u32>;
@group(0) @binding(6) var<storage, read_write> ends: array<vec2u>;
fn corner(i: u32) -> u32 { return owners[slots[i]] - 1u; }
fn pair(i: u32) -> vec2u {
  let a = corner(i);
  let b = corner(next(i));
  return vec2u(min(a, b), max(a, b));
}
${each(`  let first = i - i % 3u;
  let p = point(first);
  if (all(cross(scaled(point(first + 1u) - p), scaled(point(first + 2u) - p)) == vec3f(0))) { return; }
  let edge = pair(i);
  var slot = hash(vec3u(edge, 0u));
  loop {
    let old = atomicCompareExchangeWeak(&sides[3u * slot], 0u, i + 1u);
    if (old.exchanged) { break; }
    if (old.old_value == 0u) { continue; }
    if (all(pair(old.old_value - 1u) == edge)) {
      atomicMax(&sides[3u * slot], i + 1u);
      break;
    }
    slot = (slot + 1u) & (u32(settings.slots) - 1u);
  }
  atomicAdd(&sides[3u * slot + 1u], 1u);
  atomicAdd(&sides[3u * slot + 2u], i);
  keys[i] = 3u * slot;
  ends[i] = edge;`, "Edges")}`;
const tracing = `${settings(["count", "sine", "cosine", "allEdges"])}
${position}
${neighbor}
@group(0) @binding(2) var<storage, read> sides: array<u32>;
@group(0) @binding(3) var<storage, read> keys: array<u32>;
@group(0) @binding(4) var<storage, read> ends: array<vec2u>;
@group(0) @binding(5) var<storage, read_write> starts: array<f32>;
@group(0) @binding(6) var<storage, read_write> stops: array<f32>;
@group(0) @binding(7) var<storage, read_write> opacity: array<f32>;
${scaled}
fn normal(a: vec3f, along: vec3f, i: u32) -> vec3f {
  return scaled(cross(along, scaled(point(next(next(i))) - a)));
}
${each(`  let slot = keys[i];
  if (sides[slot] != i + 1u) { return; }
  let edge = ends[i];
  if (settings.allEdges == 0 && sides[slot + 1u] == 2u) {
    let other = sides[slot + 2u] - i;
    let a = point(edge.x);
    let along = scaled(point(edge.y) - a);
    let one = normal(a, along, i);
    let two = normal(a, along, other);
    if (length(cross(one, two)) * settings.cosine <= -dot(one, two) * settings.sine) { return; }
  }
  starts[i] = f32(edge.x);
  stops[i] = f32(edge.y);
  opacity[i] = 1.0;`)}`;

const positions = points({ position: vector(3) });
const topology = memo((mesh: Mesh) => {
  const { vertices: length } = about(mesh);
  atMost(length / 3, Math.floor(most / 3), "triangles");
  const recipe = recipeOf(mesh), base = columnOf(recipe?.base ?? mesh, "position");
  const position = recipe ? positionsOnCard(base, recipe.laid.drawn.spots, length) : base;
  const room = 2 ** Math.ceil(Math.log2(1.5 * length)), sizes = [room, 0, 0];
  const { owners, slots, places } = run(welding, length, sizes, [position], { owners: room, slots: length, places: 3 * length }, undefined, "Edges");
  const { sides, keys, ends } = run(joining, length, sizes, [position, owners, slots], { sides: 3 * room, keys: length, ends: 2 * length }, undefined, "Edges");
  const points = fromRecord(positions, { length, position: places });
  const bounds: { current?: Column; previous?: Column } = {};
  lineBounds.set(points, () => {
    if (!isColumn(position) || !recipe && mesh.box) return meshBox(mesh);
    if (!recipe && originOf(mesh) !== mesh) return guessOf(mesh, null) ?? meshBox(mesh);
    const box = bounds.current ??= boxAround(position);
    if (!box.isRead && goOn(true)) return bounds.previous?.isRead ? sixOf(bounds.previous.read()) : null;
    return sixOf(box.read());
  });
  return { length, points, bounds, tables: [position, sides, keys, ends] };
});

export function edgesOf(mesh: Mesh, angle: number, width: number): Lines | null {
  if (!about(mesh).vertices) return null;
  const { length, points, bounds, tables } = topology(mesh);
  const last = drawn.last as typeof bounds | undefined;
  if (last !== bounds) bounds.previous = last?.current;
  drawn.last = bounds;
  const limit = Math.min(180, Math.max(0, angle)), radians = Math.PI / 180;
  const sine = Math.sin(Math.min(limit, 180 - limit) * radians), cosine = Math.sin((90 - limit) * radians);
  const links = run(tracing, length, [sine, cosine, Number(limit === 0)], tables, { from: length, to: length, opacity: length });
  return { points, links: fromRecord(linksShape, { length, ...links }), width };
}

type Row = {
  /** Up to 1,333,333 triangles, joining corners at the same position. */
  mesh: Mesh<{ position: Kind<Vector3> }> | null;
  /** Keep borders and bends above this many degrees, or set zero for every triangle edge. */
  angle: Degrees<0, 180> & Step<0.1> | null;
  /** How thick the lines are. */
  thickness: Range<0> & Step<0.1> | null;
};

type Result = {
  /** The lines for Render or Object, with positive opacity on links in use. */
  lines: Lines | null;
};

export default class Edges {
  static meta = {
    name: "Edges",
    description: "Draw the edges of a mesh once, keeping open borders and sharp folds",
    tags: ["wireframe", "edges", "outline", "lines", "crease", "border", "triangle", "mesh", "wire", "plotter", "3d"],
    accent: "#8fd0c0",
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round">
      <path d="M2 13 6 3l10 8-7 4-7-2ZM6 3l3 12"/><path d="M2 13l14-2" stroke-dasharray="2 2" opacity=".55"/>
    </svg>`,
  };
  view = home;
  angle: Degrees<0, 180> & Step<0.1> = 0.1;
  thickness: Range<0> & Step<0.1> = 2;

  execute(given: readonly Row[]): Result[] {
    return given.map(({ mesh, angle, thickness }) => ({
      lines: mesh && angle !== null && thickness !== null ? edgesOf(mesh, angle, thickness) : null,
    }));
  }

  display({ angle, thickness }: Row) {
    const { outputs, index } = all<Edges>(), result = outputs[index], loose = !plugged("mesh");
    const lines = result && loose && angle !== null && thickness !== null ? edgesOf(previewBox(), angle, thickness) : result?.lines;
    const picture = lines && portrait([lines], this.view);
    return plate(
      preview(this, picture, loose).ports({ input: "mesh", output: "lines" }),
      field("angle"), field("thickness"),
    );
  }
}
