import type { Bounds, Numbers } from "@gemma/core";
import { dense, light, memo } from "@gemma/core/internal.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { computeColumns, type Data } from "@gemma/graphics/pass.ts";
import { language, packed, structOf, type Entry, type Program } from "@gemma/graphics/program.ts";
import { loadsOf, lookup, share, sorted, visiting, visits } from "./near.ts";
import { bindings, each, group, look, real, settings, threeOf } from "./on-card.ts";
import { three } from "@gemma/graphics/matrices.ts";
import type { Force } from "./shapes.ts";

export type Pushing = Pick<Force, "push" | "numbers" | "lists" | "images">;
const { ceil, max, min } = Math, wide = 5, pairs = 2 ** 28, none = new Float32Array(8);
const near = (value: string) => `clamp(${value}, vec3f(-1e15), vec3f(1e15))`;

const placeOf = (bare: string, name: string) => bare.search(new RegExp(`\\bfn\\s+${name}\\s*\\(`));
function lacks(bare: string, inputs: readonly Entry[]) {
  const at = placeOf(bare, "meet"), lists = inputs.filter(({ type }) => type.startsWith("array")).length;
  const words = at < 0 ? null : !inputs.some(({ name, type }) => name === "reach" && type === "f32") ? "meet needs this line at the top: input reach: f32 = 50;"
    : lists > 3 ? "A shader with meet can take at most 3 lists." : null;
  return words === null ? null : [words, at] as const;
}

export const { program, judge, sourceType } = language({
  lacks, taken: ["square", "push", "meet"], hint: "Expected fn push(p: Particle) -> vec3f", most: { textures: 12, lists: 4 },
  place: i => `@group(0) @binding(${i + 2})`,
  tools: `${look}
@group(0) @binding(1) var smoothly: sampler;
struct Particle { position: vec3f, velocity: vec3f, age: f32 }`,
  words: [["p.position", "Where the particle is"], ["p.velocity", "Its way in one second"], ["p.age", "0 at its start, 1 at its end"],
    ["fn meet(p: Particle, other: Particle)", "The push from each particle nearer than reach. Their average counts"], ["look(image, uv)", "The color of a texture there"]],
});

const meets = memo(({ bare }: Program) => placeOf(bare, "meet") >= 0);
export const reachOf = (made: Program, numbers: Numbers) => meets(made) ? numbers[4 * made.settings.findIndex(({ name }) => name === "reach")] : null;
const particle = (at: string, i: string) => `Particle(${at}, ${threeOf("gemmaMotion", `${wide}u * ${i}`)}, gemmaMotion[${wide}u * ${i} + 3u])`;
const meeting = `      let gemmaOne = meet(me, ${particle("row.xyz", "j")});
      if (gemmaReal(gemmaOne)) { gemmaMet += vec4f(gemmaOne, 1); }`;
export const pushing = memo((made: Program) => {
  const first = 2 + made.textures.length + made.arrays.length, met = meets(made), last = first + (met ? 4 : 3);
  return `${made.code}
${light.wgsl}
${structOf("GemmaSettings", ["gemmaRun: vec2f", "gemmaStep: f32", "gemmaCells: f32", ...made.fields])}
@group(0) @binding(0) var<uniform> gemmaSettings: GemmaSettings;
${["Motion", "Sum", ...met ? [] : ["Position"]].map((name, i) => `@group(0) @binding(${first + i}) var<storage, read> gemma${name}: array<f32>;`).join("\n")}
${met ? lookup(first + 2) : ""}
@group(0) @binding(${last}) var<storage, read_write> gemmaPushed: array<f32>;
${real}
@compute @workgroup_size(${share})
fn gemmaPush(@builtin(global_invocation_id) id: vec3u) {
  gemmaBegin();
  let count = u32(gemmaSettings.gemmaRun.x);
  let n = id.x + ${share}u * u32(gemmaSettings.gemmaRun.y);
  if (n >= count) { return; }
  ${met ? "let spot = gemmaRows[n];\n  let i = bitcast<u32>(spot.w);\n  let at = spot.xyz;" : `let i = n;\n  let at = ${threeOf("gemmaPosition", "3u * i")};`}
  let me = ${particle("at", "i")};
  var way = vec3f();
  ${!met || placeOf(made.bare, "push") >= 0 ? "way += push(me);" : ""}
  ${met ? `var gemmaMet = vec4f();
  if (gemmaSettings.gemmaCells > 0) {
${visiting({ at: "at", wide: "gemmaSettings.reach", cells: "gemmaSettings.gemmaCells" }, meeting)}
  } else {
    let row = gemmaRows[count];
    let j = bitcast<u32>(row.w);
    if (distance(row.xyz, at) < gemmaSettings.reach) {
${meeting}
    }
  }
  way += gemmaMet.xyz / max(1.0, gemmaMet.w);` : ""}
  let a = ${wide}u * i;
  let more = way * gemmaSettings.gemmaStep;
  let velocity = ${near(`${threeOf("gemmaSum", "a")} + select(vec3f(), more, gemmaReal(more))`)};
  for (var k = 0u; k < 3; k++) { gemmaPushed[a + k] = velocity[k]; }
  gemmaPushed[a + 3u] = gemmaMotion[a + 3u];
  gemmaPushed[a + 4u] = gemmaMotion[a + 4u];
}`;
});

function listed(position: Float32Array) {
  const count = position.length / 3, rows = new Float32Array(4 * count), names = new Uint32Array(rows.buffer);
  for (let i = 0; i < count; i++) rows.set(position.subarray(3 * i, 3 * i + 3), 4 * i), names[4 * i + 3] = i;
  return { rows, spans: none, cells: 0 };
}

export function pushed(position: Data, motion: Data, forces: readonly Pushing[], count: number, seconds: number, alone = false) {
  const grids = new Map<number, ReturnType<typeof listed | typeof sorted>>();
  function gridOf(near: number) {
    const reach = max(1e-6, near);
    let grid = grids.get(reach);
    if (!grid) grids.set(reach, grid = alone && position instanceof Float32Array ? listed(position) : sorted(position, reach));
    return grid;
  }
  return forces.reduce((sum, force): Data => {
    const { push, numbers, images, lists } = dense(force);
    const made = program(push), reach = reachOf(made, numbers), grid = reach === null ? null : gridOf(reach);
    return computeColumns({
      code: pushing(made), entry: "gemmaPush", groups: ceil(count / share), smooth: true,
      numbers: packed(made, numbers, [count, 0, 0, 0, seconds, 0, 0, 0, grid?.cells ?? 0, 0, 0, 0]), images: images.map(({ picture }) => picture ?? null),
      tables: [...lists.map(({ numbers }) => Float32Array.from(numbers)), motion, sum, ...grid ? [grid.rows, grid.spans] : [position]], columns: { motion: wide * count },
      ...grid && "wide" in grid && count * count > pairs && { split: { loads: loadsOf(grid), most: pairs } },
    }).motion;
  }, motion);
}

const moving = `${settings(["count", "kept", "gone", "step"])}
${bindings(["places", "motions", "shifts", "births"], ["position", "motion"])}
${each(`  let kept = u32(settings.kept);
  if (i >= kept) {
    let a = 8u * (i - kept);
    for (var k = 0u; k < 3; k++) { position[3u * i + k] = births[a + k]; }
    for (var k = 0u; k < ${wide}; k++) { motion[${wide}u * i + k] = births[a + 3u + k]; }
    return;
  }
  var low = 0u;
  var high = u32(settings.gone);
  while (low < high) {
    let middle = (low + high) / 2u;
    if (shifts[middle] <= f32(i)) { low = middle + 1u; } else { high = middle; }
  }
  let old = i + low;
  let a = ${wide}u * old;
  let place = ${near(`${threeOf("places", "3u * old")} + settings.step * ${threeOf("motions", "a")}`)};
  for (var k = 0u; k < 3; k++) { position[3u * i + k] = place[k]; }
  for (var k = 0u; k < ${wide}; k++) { motion[${wide}u * i + k] = motions[a + k] + select(0.0, settings.step * motions[a + 4u], k == 3u); }`)}`;

export function moved(living: { readonly position: Data; readonly motion: Data } | null | undefined, gone: Numbers, births: Float32Array, count: number, seconds: number) {
  const born = births.length / 8;
  return computeColumns({
    code: moving, groups: ceil(count / group), numbers: Float32Array.of(count, count - born, gone.length, seconds),
    tables: [living?.position ?? none, living?.motion ?? none, gone.length ? Float32Array.from(gone, (i, k) => i - k) : none, born ? births : none],
    columns: { position: 3 * count, motion: wide * count },
  });
}

const reaching = `@group(0) @binding(0) var<uniform> settings: vec4f;
${bindings(["places", "motions"], ["reach"])}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let count = u32(settings.x);
  let first = id.x * ${group}u;
  if (first >= count) { return; }
  var low = vec3f(1e30);
  var high = vec3f(-1e30);
  for (var i = first; i < min(count, first + ${group}u); i++) {
    let next = ${near(`${threeOf("places", "3u * i")} + settings.y * ${threeOf("motions", `${wide}u * i`)}`)};
    low = min(low, next);
    high = max(high, next);
  }
  for (var k = 0u; k < 3; k++) {
    reach[6u * id.x + k] = low[k];
    reach[6u * id.x + 3u + k] = high[k];
  }
}`;

export const foreseePushed = (forces: readonly Pushing[]) => foresee(() => {
  const made = forces.map(({ push }) => program(push));
  return [...made.map(pushing), ...made.some(meets) ? visits : []];
});
export function foreseeMoved(forces: readonly Pushing[]) {
  foresee(() => [moving, reaching]);
  foreseePushed(forces);
}
export function reached(position: Data, motion: Data, count: number, seconds: number) {
  const rows = ceil(count / group), { reach } = computeColumns({
    code: reaching, groups: ceil(rows / 64), numbers: Float32Array.of(count, seconds, 0, 0), tables: [position, motion], brief: { reach: 6 * rows },
  });
  reach.fetch();
  return reach;
}

export function boxFrom(reach: ArrayLike<number>, births: ArrayLike<number>): Bounds {
  const box = three((): [number, number] => [Infinity, -Infinity]);
  for (const [list, row, high] of [[reach, 6, 3], [births, 8, 0]] as const) for (let at = 0; at < list.length; at += row) for (let k = 0; k < 3; k++) {
    box[k][0] = min(box[k][0], list[at + k]);
    box[k][1] = max(box[k][1], list[at + k + high]);
  }
  return box;
}
