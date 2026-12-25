import { light } from "@gemma/core";
import { computeColumns, pack } from "@gemma/graphics/pass.js";
import { language, startsOf } from "@gemma/graphics/program.js";
import { lookup, sorted, visiting } from "./near.js";
import { bindings } from "./on-card.js";
import { once } from "./surface.js";

const { ceil, max, min } = Math, group = 256, wide = 5, none = new Float32Array(8);
const triple = (name, at) => `vec3f(${name}[${at}], ${name}[${at} + 1u], ${name}[${at} + 2u])`;
const near = value => `clamp(${value}, vec3f(-1e15), vec3f(1e15))`;

const plainOf = body => body.replace(/\/\/.*|\/\*[^]*?\*\//g, note => note.replace(/[^\n]/g, " "));
const says = (body, name) => new RegExp(`^.*\\bfn\\s+${name}\\s*\\(.*$`, "m").exec(plainOf(body));
function lacks(body, inputs) {
  const meeting = says(body, "meet"), lists = inputs.filter(({ type }) => type.startsWith("array")).length;
  const text = !meeting ? null : !inputs.some(({ name, type }) => name === "reach" && type === "f32") ? "meet needs this line at the top: input reach: f32 = 50;"
    : lists > 3 ? "A program with meet can take at most 3 lists." : null;
  return text && { text, line: meeting[0], place: [body.slice(0, meeting.index).split("\n").length, 1 + meeting[0].search(/\S/)] };
}

export const { program, judge, page } = language({
  lacks, taken: ["smoothly", "push", "meet"], hint: "Expected fn push(p: Particle) -> vec3f", most: { pictures: 12, lists: 4 },
  place: i => `@group(0) @binding(${i + 2})`,
  tools: `fn look(picture: texture_2d<f32>, uv: vec2f) -> vec4f { return textureSampleLevel(picture, smoothly, vec2f(uv.x, 1 - uv.y), 0.0); }
struct Particle { position: vec3f, velocity: vec3f, age: f32 }`,
  words: [["p.position", "Where the particle is"], ["p.velocity", "Its way in one second"], ["p.age", "0 at its start, 1 at its end"],
    ["fn meet(p: Particle, other: Particle)", "The push from each particle nearer than reach. Their average counts"], ["look(image, uv)", "The color of a picture there"]],
});

const settingsOf = settings => pack({ gemmaCount: 1, gemmaStep: 1, gemmaCells: 1, ...settings });
export const meets = once(({ body }) => !!says(body, "meet"));
export const reachOf = (made, numbers) => meets(made) ? numbers[4 * made.settings.findIndex(({ name }) => name === "reach")] : null;
const particle = (at, i) => `Particle(${at}, ${triple("gemmaMotion", `${wide}u * ${i}`)}, gemmaMotion[${wide}u * ${i} + 3u])`;
const meeting = `      let gemmaOne = meet(me, ${particle("row.xyz", "j")});
      if (gemmaReal(gemmaOne)) { gemmaMet += f32(stride) * vec4f(gemmaOne, 1); }`;
export const pushing = once(made => {
  const first = 2 + made.pictures.length + made.arrays.length, met = meets(made), last = first + (met ? 4 : 3);
  return `${made.code}
${light.wgsl}
struct GemmaSettings { ${settingsOf(startsOf(made).settings).fields} }
@group(0) @binding(0) var<uniform> settings: GemmaSettings;
@group(0) @binding(1) var smoothly: sampler;
${["Motion", "Sum", ...met ? [] : ["Position"]].map((name, i) => `@group(0) @binding(${first + i}) var<storage, read> gemma${name}: array<f32>;`).join("\n")}
${met ? lookup(first + 2) : ""}
@group(0) @binding(${last}) var<storage, read_write> gemmaPushed: array<f32>;
fn gemmaReal(v: vec3f) -> bool { return all((bitcast<vec3u>(v) & vec3u(0x7f800000u)) != vec3u(0x7f800000u)); }
@compute @workgroup_size(${group})
fn gemmaPush(@builtin(global_invocation_id) id: vec3u) {
  ${made.initialize}
  if (id.x >= u32(settings.gemmaCount)) { return; }
  ${met ? "let spot = gemmaRows[id.x];\n  let i = bitcast<u32>(spot.w);\n  let at = spot.xyz;" : `let i = id.x;\n  let at = ${triple("gemmaPosition", "3u * i")};`}
  let me = ${particle("at", "i")};
  var way = vec3f();
  ${!met || says(made.body, "push") ? "way += push(me);" : ""}
  ${met ? `var gemmaMet = vec4f();
  if (settings.gemmaCells > 0) {
${visiting({ at: "at", wide: "settings.reach", cells: "settings.gemmaCells" }, meeting)}
  } else {
    let row = gemmaRows[u32(settings.gemmaCount)];
    let j = bitcast<u32>(row.w);
    let stride = 1u;
    if (distance(row.xyz, at) < settings.reach) {
${meeting}
    }
  }
  way += gemmaMet.xyz / max(1.0, gemmaMet.w);` : ""}
  let a = ${wide}u * i;
  let more = way * settings.gemmaStep;
  let velocity = ${near(`${triple("gemmaSum", "a")} + select(vec3f(), more, gemmaReal(more))`)};
  for (var k = 0u; k < 3; k++) { gemmaPushed[a + k] = velocity[k]; }
  gemmaPushed[a + 3u] = gemmaMotion[a + 3u];
  gemmaPushed[a + 4u] = gemmaMotion[a + 4u];
}`;
});

function listed(position) {
  const count = position.length / 3, rows = new Float32Array(4 * count), names = new Uint32Array(rows.buffer);
  for (let i = 0; i < count; i++) rows.set(position.subarray(3 * i, 3 * i + 3), 4 * i), names[4 * i + 3] = i;
  return { rows, spans: none, cells: 0 };
}

export function pushed(position, motion, forces, count, seconds, alone = false) {
  const grids = new Map();
  function gridOf(made, numbers) {
    const reach = max(1e-6, reachOf(made, numbers));
    if (!grids.has(reach)) grids.set(reach, alone ? listed(position) : sorted(position, reach));
    return grids.get(reach);
  }
  return forces.reduce((sum, { source, numbers, images, lists }) => {
    const made = program(source), { rows, spans, cells } = meets(made) ? gridOf(made, numbers) : { cells: 0 };
    return computeColumns({
      code: pushing(made), entry: "gemmaPush", groups: ceil(count / group), smooth: true,
      numbers: Float32Array.of(count, 0, 0, 0, seconds, 0, 0, 0, cells, 0, 0, 0, ...numbers), images: images.map(({ picture }) => picture ?? null),
      tables: [...lists.map(({ numbers }) => Float32Array.from(numbers)), motion, sum, ...rows ? [rows, spans] : [position]], columns: { motion: wide * count },
    }).motion;
  }, motion);
}

const moving = `struct Settings { count: f32, kept: f32, gone: f32, step: f32 }
@group(0) @binding(0) var<uniform> settings: Settings;
${bindings(["places", "motions", "shifts", "births"], ["position", "motion"])}
@compute @workgroup_size(${group})
fn main(@builtin(global_invocation_id) id: vec3u) {
  let i = id.x;
  let kept = u32(settings.kept);
  if (i >= u32(settings.count)) { return; }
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
  let place = ${near(`${triple("places", "3u * old")} + settings.step * ${triple("motions", "a")}`)};
  for (var k = 0u; k < 3; k++) { position[3u * i + k] = place[k]; }
  for (var k = 0u; k < ${wide}; k++) { motion[${wide}u * i + k] = motions[a + k]; }
  motion[${wide}u * i + 3u] += settings.step * motions[a + 4u];
}`;

export function moved(living, gone, births, count, seconds) {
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
    let next = ${near(`${triple("places", "3u * i")} + settings.y * ${triple("motions", `${wide}u * i`)}`)};
    low = min(low, next);
    high = max(high, next);
  }
  for (var k = 0u; k < 3; k++) {
    reach[6u * id.x + k] = low[k];
    reach[6u * id.x + 3u + k] = high[k];
  }
}`;

export function reached(position, motion, count, seconds) {
  const rows = ceil(count / group), { reach } = computeColumns({
    code: reaching, groups: ceil(rows / 64), numbers: Float32Array.of(count, seconds, 0, 0), tables: [position, motion], brief: { reach: 6 * rows },
  });
  reach.fetch();
  return reach;
}

export function boxFrom(reach, births) {
  const box = Array.from({ length: 3 }, () => [Infinity, -Infinity]);
  for (const [list, row, high] of [[reach, 6, 3], [births, 8, 0]]) for (let at = 0; at < list.length; at += row) for (let k = 0; k < 3; k++) {
    box[k][0] = min(box[k][0], list[at + k]);
    box[k][1] = max(box[k][1], list[at + k + high]);
  }
  return box;
}
