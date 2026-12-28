import type { Numbers } from "@gemma/core";
import { memo } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { computeColumns, type Data } from "@gemma/graphics/pass.ts";
import { bindings, each, group, settings, threeOf } from "./on-card.ts";

type Names = readonly string[];
interface Visit { readonly at: string; readonly wide: string; readonly cells: string; readonly stride?: string }
const { ceil, max } = Math, block = 512, digits = 256, least = 24;
export const share = 64;

const whole = (tables: Names, columns: Names) => bindings(tables, columns).replaceAll("array<f32>", "array<u32>");

const cells = `fn gemmaCell(p: vec3f, wide: f32) -> vec3i {
  return select(vec3i(clamp(floor(p / wide), vec3f(-1e9), vec3f(1e9))), bitcast<vec3i>(select(p, vec3f(0), p == vec3f(0))), wide == 0);
}
fn gemmaKey(cell: vec3i, cells: u32) -> u32 {
  let n = bitcast<vec3u>(cell) * vec3u(0x9e3779b1u, 0x85ebca6bu, 0xc2b2ae35u);
  var mixed = n.x ^ (n.y >> 7u) ^ (n.y << 25u) ^ (n.z >> 15u) ^ (n.z << 17u);
  mixed = (mixed ^ (mixed >> 15u)) * 0x2c1b3c6du;
  return (mixed ^ (mixed >> 12u)) & (cells - 1u);
}`;

const perBlock = (body: string) => `@compute @workgroup_size(1)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let first = id.x * ${block}u;
  let end = min(first + ${block}u, u32(settings.count));
${body}
}`;
const run = <C extends string>(code: string, groups: number, numbers: Numbers, tables: readonly Data[], columns: Readonly<Record<C, number>>) => computeColumns({ code, groups, numbers: Float32Array.of(...numbers, 0, 0, 0, 0).slice(0, 4), tables, brief: columns });

const keying = `${settings(["count", "wide", "cells"])}
@group(0) @binding(1) var<storage, read> position: array<f32>;
@group(0) @binding(2) var<storage, read_write> keys: array<u32>;
@group(0) @binding(3) var<storage, read_write> order: array<u32>;
${cells}
${each(`  keys[i] = gemmaKey(gemmaCell(${threeOf("position", "3u * i")}, settings.wide), u32(settings.cells));
  order[i] = i;`)}`;

const tallying = `${settings(["count", "shift"])}
${whole(["keys"], ["tally"])}
${perBlock(`  let blocks = (u32(settings.count) + ${block - 1}u) / ${block}u;
  var found = array<u32, ${digits}>();
  for (var i = first; i < end; i++) { found[(keys[i] >> u32(settings.shift)) & ${digits - 1}u]++; }
  for (var k = 0u; k < ${digits}u; k++) { tally[k * blocks + id.x] = found[k]; }`)}`;

const summing = `${settings(["count"])}
${whole(["list"], ["sums"])}
${perBlock(`  var sum = 0u;
  for (var i = first; i < end; i++) { sum += list[i]; }
  sums[id.x] = sum;`)}`;
const joining = `${settings(["count"])}
${whole(["sums"], ["starts"])}
${each(`  var sum = 0u;
  for (var k = 0u; k < i; k++) { sum += sums[k]; }
  starts[i] = sum;`)}`;
const running = `${settings(["count"])}
${whole(["list", "starts"], ["before"])}
${perBlock(`  var sum = starts[id.x];
  for (var k = 0u; k < ${block}u && first + k < end; k++) {
    before[first + k] = sum;
    sum += list[first + k];
  }`)}`;
function before(list: Data, count: number) {
  const blocks = ceil(count / block), { sums } = run(summing, blocks, [count], [list], { sums: blocks });
  const { starts } = run(joining, ceil(blocks / group), [blocks], [sums], { starts: blocks });
  return run(running, blocks, [count], [list, starts], { before: count }).before;
}

const sorting = `${settings(["count", "shift"])}
${whole(["oldKeys", "oldOrder", "starts"], ["keys", "order"])}
${perBlock(`  let blocks = (u32(settings.count) + ${block - 1}u) / ${block}u;
  var next = array<u32, ${digits}>();
  for (var k = 0u; k < ${digits}u; k++) { next[k] = starts[k * blocks + id.x]; }
  for (var n = 0u; n < ${block}u && first + n < end; n++) {
    let i = first + n;
    let digit = (oldKeys[i] >> u32(settings.shift)) & ${digits - 1}u;
    keys[next[digit]] = oldKeys[i];
    order[next[digit]] = oldOrder[i];
    next[digit]++;
  }`)}`;

const laying = `${settings(["count"])}
@group(0) @binding(1) var<storage, read> position: array<f32>;
@group(0) @binding(2) var<storage, read> keys: array<u32>;
@group(0) @binding(3) var<storage, read> order: array<u32>;
@group(0) @binding(4) var<storage, read_write> rows: array<vec4f>;
@group(0) @binding(5) var<storage, read_write> spans: array<u32>;
${each(`  rows[i] = vec4f(${threeOf("position", "3u * order[i]")}, bitcast<f32>(order[i]));
  if (i == 0u || keys[i - 1u] != keys[i]) { spans[2u * keys[i]] = i; }
  if (i + 1u == u32(settings.count) || keys[i + 1u] != keys[i]) { spans[2u * keys[i] + 1u] = i + 1u; }`)}`;

export const sortings = [keying, tallying, summing, joining, running, sorting, laying];
export function sorted(position: Data, wide: number) {
  const count = position.length / 3, blocks = ceil(count / block), bits = count > digits / 2 ? 16 : 8, held = 2 ** bits;
  let { keys, order } = run(keying, ceil(count / group), [count, wide, held], [position], { keys: count, order: count });
  for (let shift = 0; shift < bits; shift += 8) {
    const { tally } = run(tallying, blocks, [count, shift], [keys], { tally: digits * blocks });
    ({ keys, order } = run(sorting, blocks, [count, shift], [keys, order, before(tally, digits * blocks)], { keys: count, order: count }));
  }
  return { count, wide, cells: held, ...run(laying, ceil(count / group), [count], [position, keys, order], { rows: 4 * count, spans: 2 * held }) };
}

export const lookup = (first: number) => `@group(0) @binding(${first}) var<storage, read> gemmaRows: array<vec4f>;
@group(0) @binding(${first + 1}) var<storage, read> gemmaSpans: array<vec2u>;
${cells}`;
export const visiting = ({ at, wide, cells, stride = "1u" }: Visit, visit: string) => `  let home = gemmaCell(${at}, ${wide});
  for (var c = 0; c < 27; c++) {
    let cell = home + vec3i(c % 3, (c / 3) % 3, c / 9) - 1;
    let span = gemmaSpans[gemmaKey(cell, u32(${cells}))];
    let stride = ${stride};
    for (var s = span.x + i % stride; s < span.y; s += stride) {
      let row = gemmaRows[s];
      let j = bitcast<u32>(row.w);
      let far = distance(row.xyz, ${at});
      if (j == i || !(far < ${wide}) || any(gemmaCell(row.xyz, ${wide}) != cell)) { continue; }
${visit}
    }
  }`;

const weighing = `${settings(["count", "wide", "cells"])}
${lookup(1)}
@group(0) @binding(3) var<storage, read_write> loads: array<f32>;
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let count = u32(settings.count);
  let first = id.x * ${share}u;
  if (first >= count) { return; }
  var most = 0u;
  var known = vec3i(0x7fffffff);
  for (var i = first; i < min(count, first + ${share}u); i++) {
    let home = gemmaCell(gemmaRows[i].xyz, settings.wide);
    if (all(home == known)) { continue; }
    known = home;
    var sum = 0u;
    for (var c = 0; c < 27; c++) {
      let span = gemmaSpans[gemmaKey(home + vec3i(c % 3, (c / 3) % 3, c / 9) - 1, u32(settings.cells))];
      sum += span.y - span.x;
    }
    most = max(most, sum);
  }
  loads[id.x] = ${share}.0 * f32(most);
}`;
export const visits = [...sortings, weighing];
export function loadsOf({ count, wide, cells, rows, spans }: ReturnType<typeof sorted>) {
  const groups = ceil(count / share);
  return run(weighing, ceil(groups / 64), [count, wide, cells], [rows, spans], { loads: groups }).loads;
}

const linking = memo(({ each: most }: { readonly each: number }) => `${settings(["count", "wide", "cells", "seen"])}
@group(0) @binding(1) var<storage, read> position: array<f32>;
${lookup(2)}
@group(0) @binding(4) var<storage, read_write> one: array<f32>;
@group(0) @binding(5) var<storage, read_write> two: array<f32>;
@group(0) @binding(6) var<storage, read_write> opacity: array<f32>;
@group(0) @binding(7) var<storage, read_write> loose: array<f32>;
${each(`  let at = ${threeOf("position", "3u * i")};
  var nearest = settings.wide;
  var found = 0u;
  var who = array<u32, ${most}>();
  var how = array<f32, ${most}>();
${visiting({ at: "at", wide: "settings.wide", cells: "settings.cells", stride: "max(1u, u32(ceil(f32(span.y - span.x) / settings.seen)))" }, `      nearest = min(nearest, far);
      if ((j < i) != (((i + j) & 1u) == 1u) || (found == ${most}u && far >= how[${most - 1}u])) { continue; }
      var k = min(found, ${most - 1}u);
      for (; k > 0u && how[k - 1u] > far; k--) {
        how[k] = how[k - 1u];
        who[k] = who[k - 1u];
      }
      how[k] = far;
      who[k] = j;
      found = min(found + 1u, ${most}u);`)}
  for (var k = 0u; k < ${most}u && k < found; k++) {
    one[${most}u * i + k] = f32(i);
    two[${most}u * i + k] = f32(who[k]);
    opacity[${most}u * i + k] = 1 - how[k] / settings.wide;
  }
  loose[i] = smoothstep(0.7, 1.0, nearest / settings.wide);`)}`);

const usual = 16, mostLinks = 2 ** 21, mostExtra = 2 ** 17, mostVisits = 2 ** 18, kinds = Array.from({ length: 9 }, (_, i) => ({ each: 1024 >> i }));
export const foreseePairs = () => foresee(() => [...sortings, ...kinds.map(linking)]);
export function pairs(position: Data, wide: number) {
  const { count, cells, rows, spans } = sorted(position, wide), kind = kinds.find(({ each }) => each > usual ? each < count && each * count <= mostExtra : each * count <= mostLinks) ?? kinds[kinds.length - 1], length = kind.each * count;
  const { one, two, opacity, loose } = computeColumns({
    code: linking(kind), groups: ceil(count / group), numbers: Float32Array.of(count, wide, cells, max(least, mostVisits / count)), tables: [position, rows, spans],
    columns: { one: length, two: length, opacity: length, loose: count },
  });
  return { from: one, to: two, opacity, loose };
}
