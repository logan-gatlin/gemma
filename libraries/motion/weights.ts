import { memo } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { computeColumns, fits, floats, isColumn, ranged, type Column } from "@gemma/graphics/pass.ts";
import type { Zone } from "./radar.ts";

interface Spots { readonly data: Float64Array | Column; readonly width: number }
const most = 1e15, group = 256;
export const least = 10_000;

const weighing = `struct Settings { count: f32, wide: f32, reach: f32, soft: f32, center: vec3f, edge: f32, normal: vec3f, flat: f32 }
@group(0) @binding(0) var<uniform> settings: Settings;
@group(0) @binding(1) var<storage, read> places: array<f32>;
@group(0) @binding(2) var<storage, read_write> weight: array<f32>;
fn real(i: u32) -> f32 { return select(0.0, places[i], (bitcast<u32>(places[i]) & 0x7f800000u) != 0x7f800000u); }
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  if (i >= u32(settings.count)) { return; }
  let at = u32(settings.wide) * i;
  var place = vec3f(real(at), real(at + 1u), 0);
  if (settings.wide > 2) { place.z = real(at + 2u); }
  let way = place - settings.center;
  let gap = select(length(way), dot(way, settings.normal), settings.flat > 0) - settings.reach;
  let away = select(max(0.0, gap), abs(gap), settings.edge > 0);
  if (away == 0) { weight[i] = 1.0; }
  else if (settings.soft == 0) { weight[i] = 0.0; }
  else { weight[i] = max(0.0, 1 - away / settings.soft); }
}`;
foresee(() => [weighing]);

const within = (n: number) => Math.abs(n) < most;
const bounded = memo((data: Float64Array) => data.every(within));
export function takes({ data, width }: Spots) {
  const count = data.length / width;
  return (width === 2 || width === 3) && count <= 65535 * group && (isColumn(data) || count >= least && bounded(data)) && fits(data.length, count);
}

export function weigh({ center, reach, soft, normal, edge }: Zone, { data, width }: Spots) {
  const numbers = [reach, soft, ...center], count = data.length / width;
  if (!numbers.every(within)) return null;
  const { weight } = computeColumns({
    code: weighing, groups: Math.ceil(count / group), tables: [floats(data)], columns: { weight: count },
    numbers: Float32Array.of(count, width, reach, soft, ...center, Number(edge), ...normal ?? [0, 0, 0], Number(!!normal)),
  });
  return ranged(weight);
}
