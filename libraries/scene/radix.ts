import { computeColumns, type Data } from "@gemma/graphics/pass.ts";
import { bindings, settings } from "./on-card.ts";

const digits = 256, block = 512;
const whole = (tables: string[], columns: string[]) => bindings(tables, columns).replaceAll("array<f32>", "array<u32>");
const digit = `${settings(["count", "shift", "blocks"])}
fn digit(key: u32) -> u32 { return (key >> u32(settings.shift)) & 255u; }`;

const tallying = `${digit}
${whole(["keys"], ["tally"])}
@group(0) @binding(3) var<storage, read_write> totals: array<atomic<u32>>;
var<workgroup> counts: array<atomic<u32>, 256>;
@compute @workgroup_size(256)
fn main(@builtin(workgroup_id) part: vec3u, @builtin(local_invocation_index) lane: u32) {
  let first = part.x * ${block}u;
  for (var k = 0u; k < ${block}u; k += 256u) {
    if (first + k + lane < u32(settings.count)) { atomicAdd(&counts[digit(keys[first + k + lane])], 1u); }
  }
  workgroupBarrier();
  let count = atomicLoad(&counts[lane]);
  tally[lane * u32(settings.blocks) + part.x] = count;
  if (count > 0u) { atomicAdd(&totals[lane], count); }
}`;

const offsets = `${digit}
${whole(["tally", "totals"], ["starts"])}
var<workgroup> sums: array<vec2u, 256>;
@compute @workgroup_size(256)
fn main(@builtin(workgroup_id) bucket: vec3u, @builtin(local_invocation_index) lane: u32) {
  let blocks = u32(settings.blocks);
  let span = (blocks + 255u) / 256u;
  let first = bucket.x * blocks + lane * span;
  let end = min(first + span, (bucket.x + 1u) * blocks);
  var own = 0u;
  for (var i = first; i < end; i++) { own += tally[i]; }
  sums[lane] = vec2u(own, select(0u, totals[lane], lane < bucket.x));
  workgroupBarrier();
  for (var step = 1u; step < 256u; step *= 2u) {
    var add = vec2u(0);
    if (lane >= step) { add = sums[lane - step]; }
    workgroupBarrier();
    sums[lane] += add;
    workgroupBarrier();
  }
  var at = sums[255].y + sums[lane].x - own;
  for (var i = first; i < end; i++) {
    starts[i] = at;
    at += tally[i];
  }
}`;

const sorting = `${digit}
${whole(["oldKeys", "oldOrder", "starts"], ["keys", "order"])}
var<workgroup> masks: array<atomic<u32>, 2048>;
var<workgroup> next: array<u32, 256>;
@compute @workgroup_size(256)
fn main(@builtin(workgroup_id) part: vec3u, @builtin(local_invocation_index) lane: u32) {
  next[lane] = starts[lane * u32(settings.blocks) + part.x];
  let bit = 1u << (lane % 32u);
  let word = lane / 32u;
  for (var k = 0u; k < ${block}u; k += 256u) {
    let i = part.x * ${block}u + k + lane;
    let live = i < u32(settings.count);
    var bucket = 0u;
    if (live) {
      bucket = digit(oldKeys[i]);
      atomicOr(&masks[8u * bucket + word], bit);
    }
    workgroupBarrier();
    if (live) {
      var at = next[bucket] + countOneBits(atomicLoad(&masks[8u * bucket + word]) & (bit - 1u));
      for (var j = 0u; j < word; j++) { at += countOneBits(atomicLoad(&masks[8u * bucket + j])); }
      keys[at] = oldKeys[i];
      order[at] = oldOrder[i];
    }
    workgroupBarrier();
    if (k + 256u < ${block}u) {
      for (var j = 0u; j < 8u; j++) { next[lane] += countOneBits(atomicExchange(&masks[8u * lane + j], 0u)); }
    }
    workgroupBarrier();
  }
}`;

export function ordered({ keys, order }: { keys: Data; order: Data }) {
  const count = keys.length, groups = Math.ceil(count / block);
  for (let shift = 0; shift < 32; shift += 8) {
    const numbers = Float32Array.of(count, shift, groups, 0);
    const { tally, totals } = computeColumns({ code: tallying, groups, numbers, tables: [keys], brief: { tally: digits * groups, totals: digits } });
    const { starts } = computeColumns({ code: offsets, groups: digits, numbers, tables: [tally, totals], brief: { starts: tally.length } });
    ({ keys, order } = computeColumns<"keys" | "order">({ code: sorting, groups, numbers, tables: [keys, order, starts], [shift === 24 ? "columns" : "brief"]: { keys: count, order: count } }));
  }
  return order;
}
