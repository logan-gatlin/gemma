import { transforms } from "@gemma/core";
import { createCamera } from "./view.js";

const cache = new WeakMap();
const axes = [[1,0,0], [-1,0,0], [0,1,0], [0,-1,0], [0,0,1], [0,0,-1]];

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

function mapsFor(objects, lamp, draw) {
  const first = objects[0].position;
  const entries = cache.get(first) ?? [];
  const key = JSON.stringify([lamp.mode, lamp.toward, lamp.position, lamp.angle,
    objects.map(o => [o.transform, o.material?.tint[3], o.material?.alpha])]);
  const found = entries.find(e => e.key === key && objects.every((o, i) =>
    e.positions[i] === o.position && e.images[i] === o.material?.image));
  if (found) return found.maps;
  const { center, radius } = bounds(objects);
  const local = !!lamp.position, point = lamp.mode === "Point";
  const eye = lamp.position ?? center.map((n, i) => n + lamp.toward[i] * 2 * radius);
  const far = radius + Math.hypot(...center.map((n,i) => n - eye[i]));
  const size = point ? 256 : 512;
  const maps = (point ? axes : [lamp.toward.map(n => -n)]).map(axis => {
    const camera = createCamera({ eye, target: eye.map((n, i) => n + axis[i]), up: [0,1,0],
      frame: [size, size], clip: [far * 1e-5, far * 1.01], lens: local ? "Perspective" : "Orthographic",
      angle: point ? 90 : lamp.angle, height: radius * 2.01 });
    const casters = objects.map(o => ({ ...o, material: o.material && { ...o.material, shader: null } }));
    const { depth } = draw(camera, { width: size, height: size }, casters, [], { aa: "Off" });
    return { depth, camera, bias: (local ? 2 * Math.tan(camera.angle * Math.PI / 360) : camera.height) / size };
  });
  entries.unshift({ key, positions: objects.map(o => o.position), images: objects.map(o => o.material?.image), maps });
  cache.set(first, entries.slice(0, 4));
  return maps;
}

export function shadowMaps(objects, lamps, draw) {
  const maps = [];
  objects = objects.filter(o => o.material?.alpha !== "Blend");
  if (!objects.some(o => o.position.length)) return { maps, lamps };
  const lights = lamps.map(lamp => {
    if (!lamp.shadows || lamp.mode === "Ambient") return lamp;
    const start = maps.length;
    if (start + (lamp.mode === "Point" ? 6 : 1) > 16) throw Error("Too many shadow maps for one draw");
    maps.push(...mapsFor(objects, lamp, draw));
    return { ...lamp, start, count: maps.length - start };
  });
  return { maps, lamps: lights };
}

export function visibility(count, binding) {
  if (!count) return "";
  return `
${Array.from({ length: count }, (_, i) => `@group(0) @binding(${binding + i}) var shadow${i}: texture_2d<f32>;`).join("\n")}
fn visibility(lamp: Lamp, pos: vec3f, normal: vec3f, toward: vec3f) -> f32 {
  for (var i = u32(lamp.start); i < u32(lamp.start + lamp.maps); i++) {
    let camera = scene.maps[i];
    let d = dot(pos - camera.eye, camera.forward);
    let pixel = camera.bias * select(1.0, d, camera.local > 0.0);
    let n = select(-normal, normal, dot(normal, toward) >= 0.0);
    let projected = camera.matrix * vec4f(pos + pixel * n, 1.0);
    if (projected.w <= 0.0 || any(abs(projected.xy) > vec2f(projected.w))) { continue; }
    let uv = projected.xy / projected.w * vec2f(0.5,-0.5) + 0.5;
    let expected = d - 1.5 * pixel;
    switch i {
      ${Array.from({length: count}, (_, i) => `case ${i}u: {
        let size = vec2i(textureDimensions(shadow${i}));
        let p = clamp(vec2i(uv * vec2f(size)), vec2i(0), size - 1);
        return select(0.0, 1.0, expected <= textureLoad(shadow${i}, p, 0).r);
      }`).join("\n")}
      default: {}
    }
  }
  return 1.0;
}`;
}
