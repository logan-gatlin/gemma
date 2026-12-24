import { transforms } from "@gemma/core";
import { compute } from "@gemma/graphics/pass.js";
import { createCamera } from "./view.js";

const cache = new WeakMap();
const axes = [[1,0,0], [-1,0,0], [0,1,0], [0,-1,0], [0,0,1], [0,0,-1]];
const sheet = `@group(0) @binding(0) var sheet: texture_storage_2d<r32float, write>;
${axes.map((_, i) => `@group(0) @binding(${i + 1}) var side${i}: texture_2d<f32>;`).join("\n")}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  let size = textureDimensions(side0);
  if (any(id.xy >= textureDimensions(sheet))) { return; }
  let cell = id.xy / size;
  let at = id.xy % size;
  var depth = 0.0;
  switch cell.x + 3u * cell.y {
    ${axes.map((_, i) => `case ${i}u: { depth = textureLoad(side${i}, at, 0).r; }`).join("\n    ")}
    default: {}
  }
  textureStore(sheet, id.xy, vec4f(depth));
}`;

function bounds(objects) {
  const min = [Infinity, Infinity, Infinity], max = min.map(n => -n);
  for (const { position, transform } of objects) {
    const pose = transforms.solid(transform ?? transforms.identity(3));
    for (let i = 0; i < position.length; i += 3) for (let k = 0; k < 3; k++) {
      const x = pose.origin[k] + pose.x[k] * position[i] + pose.y[k] * position[i+1] + pose.z[k] * position[i+2];
      min[k] = Math.min(min[k], x);
      max[k] = Math.max(max[k], x);
    }
  }
  const center = min.map((n,i) => (n + max[i]) / 2);
  const radius = Math.max(0.001, Math.hypot(...max.map((n,i) => n - center[i])));
  return { center, radius };
}

function shadowOf(objects, lamp, draw) {
  const first = objects[0].position;
  const entries = cache.get(first) ?? [];
  const key = JSON.stringify([lamp.mode, lamp.toward, lamp.position, lamp.angle,
    objects.map(o => [o.transform, o.material?.tint[3]])]);
  const found = entries.find(e => e.key === key && objects.every((o, i) =>
    e.positions[i] === o.position && e.images[i] === o.material?.image));
  if (found) return found.shadow;
  const { center, radius } = bounds(objects);
  const local = !!lamp.position, point = lamp.mode === "Point";
  const eye = lamp.position ?? center.map((n, i) => n + lamp.toward[i] * 2 * radius);
  const far = radius + Math.hypot(...center.map((n,i) => n - eye[i]));
  const size = point ? 256 : 512;
  const views = (point ? axes : [lamp.toward.map(n => -n)]).map(axis => {
    const camera = createCamera({ eye, target: eye.map((n, i) => n + axis[i]), up: [0,1,0],
      frame: [size, size], clip: [far * 1e-5, far * 1.01], lens: local ? "Perspective" : "Orthographic",
      angle: point ? 90 : lamp.angle, height: radius * 2.01 });
    const casters = objects.map(o => ({ ...o, material: o.material && { ...o.material, shader: null } }));
    const { depth } = draw(camera, { width: size, height: size }, casters, [], { aa: "Off", solid: true });
    return { depth, camera, bias: (local ? 2 * Math.tan(camera.angle * Math.PI / 360) : camera.height) / size };
  });
  const shadow = { views, depth: point ? compute({ width: 3 * size, height: 2 * size, code: sheet,
    images: views.map(view => view.depth), targets: { depth: "r32f" } }).depth : views[0].depth };
  entries.unshift({ key, positions: objects.map(o => o.position), images: objects.map(o => o.material?.image), shadow });
  cache.set(first, entries.slice(0, 4));
  return shadow;
}

export function shadowMaps(objects, lamps, draw) {
  const maps = [];
  if (!objects.some(o => o.position.length)) return { maps, lamps };
  let start = 0;
  const lights = lamps.map(lamp => {
    if (!lamp.shadows || lamp.mode === "Ambient") return lamp;
    const shadow = shadowOf(objects, lamp, draw), first = start;
    start += shadow.views.length;
    return { ...lamp, start: first, count: shadow.views.length, sheet: maps.push(shadow) - 1 };
  });
  return { maps, lamps: lights };
}

export function visibility(count, binding) {
  if (!count) return "";
  return `
${Array.from({ length: count }, (_, i) => `@group(0) @binding(${binding + i}) var shadow${i}: texture_2d<f32>;`).join("\n")}
fn visibility(lamp: Lamp, pos: vec3f, normal: vec3f, toward: vec3f) -> f32 {
  for (var i = 0u; i < u32(lamp.maps); i++) {
    let camera = scene.maps[u32(lamp.start) + i];
    let d = dot(pos - camera.eye, camera.forward);
    let pixel = camera.bias * select(1.0, d, camera.local > 0.0);
    let n = select(-normal, normal, dot(normal, toward) >= 0.0);
    let projected = camera.matrix * vec4f(pos + pixel * n, 1.0);
    if (projected.w <= 0.0 || any(abs(projected.xy) > vec2f(projected.w))) { continue; }
    let uv = projected.xy / projected.w * vec2f(0.5,-0.5) + 0.5;
    let expected = d - 1.5 * pixel;
    let cells = select(vec2u(1), vec2u(3, 2), lamp.maps > 1.0);
    let cell = vec2u(i % 3u, i / 3u);
    switch u32(lamp.sheet) {
      ${Array.from({length: count}, (_, i) => `case ${i}u: {
        let size = textureDimensions(shadow${i}) / cells;
        let p = cell * size + min(vec2u(uv * vec2f(size)), size - 1u);
        return select(0.0, 1.0, expected <= textureLoad(shadow${i}, p, 0).r);
      }`).join("\n")}
      default: {}
    }
  }
  return 1.0;
}`;
}
