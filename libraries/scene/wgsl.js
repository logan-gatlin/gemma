import { light } from "@gemma/core";
import { physical, transparency } from "./lighting.js";
import { visibility } from "./shadows.js";
import { scaleAt } from "./view.js";
import { artwork, coordinates, shaders } from "./artwork.js";
import { surfaceType } from "./material.js";

const tile = 16, limit = 128 * 1024 * 1024, maxReferences = 4_000_000;
const finer = 2 ** 23 * 1022;
const real = new Float32Array(1), bits = new Uint32Array(real.buffer);
function powerOf(n) {
  real[0] = n;
  bits[0] &= 0x7f800000;
  return real[0];
}

function unavailable(palette, reason) {
  if (!palette.basic) throw Error("This picture needs WebGPU. " + reason);
  return null;
}

function slope(ax, ay, bx, by) {
  const n = (bx - ax) / (by - ay);
  return Math.abs(n) < 1e30 ? n : 0;
}

export function gpuFrame(camera, width, height, lights, palette, samples) {
  if (process.env.GEMMA_RENDER === "cpu") return unavailable(palette, "CPU rendering selected.");
  if (Math.max(width, height) > 8192) return unavailable(palette, "Frame exceeds the GPU texture limit.");
  const pictures = palette.images.length, shadows = palette.maps.length;
  if (pictures + shadows > 16)
    throw Error(`Render can use 16 material pictures and lights with shadows together. This scene has ${pictures + shadows}.`);
  const columns = Math.ceil(width / tile), rows = Math.ceil(height / tile);
  const bins = new Array(columns * rows);
  let faces = new Float64Array(7 * 1024), count = 0, references = 0;
  const views = palette.maps.flatMap(map => map.views);
  const extra = palette.physical || palette.blend;
  const stride = (palette.uv ? 32 : 20) + (extra ? 4 : 0);
  let triangles = new Float32Array(128 * stride);
  function attributes(t, id, face, fade, uv, start, points, o, sx, sy) {
    if ((t + 1) * stride * 4 > limit) return;
    const at = t * stride;
    if (at >= triangles.length) {
      const next = new Float32Array(Math.min(limit / 4, triangles.length * 2));
      next.set(triangles);
      triangles = next;
    }
    const style = palette.styles[id], opacity = style.opacity * fade;
    triangles[at + 7] = face;
    triangles[at + 11] = id + 1;
    triangles[at + 15] = style.image + 32 * style.shader;
    triangles[at + 19] = opacity;
    if (extra) triangles.set([style.roughness, style.metal, style.environment, style.soft ? 2 : Number(opacity < 1 && !palette.solid)], at + stride - 4);
    if (palette.uv && uv) coordinates(triangles, at + 20, uv, start, points, o, sx, sy, width / 2, height / 2, camera.angle > 0);
  }
  function triangle(t, ax, ay, bx, by, cx, cy) {
    const left = Math.max(0, Math.floor(Math.min(ax, bx, cx) / tile));
    const right = Math.min(columns, Math.ceil(Math.max(ax, bx, cx) / tile));
    const top = Math.max(0, Math.floor(ay / tile)), bottom = Math.min(rows, Math.ceil(cy / tile));
    if (left >= right || top >= bottom) return;
    references += (right - left) * (bottom - top);
    if (references > maxReferences) return;
    if (count * 7 === faces.length) {
      const next = new Float64Array(faces.length * 2);
      next.set(faces);
      faces = next;
    }
    faces.set([ax, ay, bx, by, cx, cy, t], count * 7);
    for (let y = top; y < bottom; y++) for (let x = left; x < right; x++)
      (bins[y * columns + x] ??= []).push(count);
    count++;
  }

  function finish(total, planes, bends, inked, inks) {
    if (references > maxReferences || total * stride * 4 > limit || width * height * 4 > limit)
      return unavailable(palette, "Scene exceeds the GPU buffer budget.");
    const lists = new Uint32Array(bins.length + 1), slopes = new Float64Array(4 * Math.max(1, count));
    for (let i = 0; i < count; i++) {
      const f = 7 * i, ax = faces[f], ay = faces[f + 1], bx = faces[f + 2], by = faces[f + 3], cx = faces[f + 4], cy = faces[f + 5];
      slopes[4 * i] = slope(ax, ay, cx, cy);
      slopes[4 * i + 1] = slope(ax, ay, bx, by);
      slopes[4 * i + 2] = slope(bx, by, cx, cy);
      slopes[4 * i + 3] = faces[f + 6];
    }
    const spots = new Float32Array(8 * Math.max(1, references)), words = new Uint32Array(spots.buffer);
    let at = 0;
    for (let i = 0; i < bins.length; i++) {
      lists[i] = at;
      const bin = bins[i];
      if (!bin) continue;
      const x = (i % columns + 0.5) * tile, y = (Math.floor(i / columns) + 0.5) * tile;
      for (let j = 0; j < bin.length; j++) {
        const face = bin[j], f = 7 * face, s = 4 * face, p = 3 * faces[f + 6], o = 8 * at++;
        const ax = faces[f] - x, ay = faces[f + 1] - y, by = faces[f + 3] - y;
        spots[o] = ay;
        spots[o + 1] = by;
        spots[o + 2] = faces[f + 5] - y;
        spots[o + 4] = ax - ay * slopes[s];
        spots[o + 5] = ax - ay * slopes[s + 1];
        spots[o + 6] = faces[f + 2] - x - by * slopes[s + 2];
        const near = planes[p] * x + planes[p + 1] * y + planes[p + 2], short = Math.fround(near);
        spots[o + 7] = short;
        words[o + 3] = face | Math.round((near - short) / powerOf(short) * finer) << 22;
      }
    }
    lists[bins.length] = at;
    for (let i = 1; i < total; i++) {
      const offset = i * stride;
      const a = planes[3 * i] / 2, b = planes[3 * i + 1] / 2;
      const grid = powerOf(Math.max(Math.abs(a), Math.abs(b), 1e-30)) / 2 ** 17;
      const nearA = Math.round(a / grid) * grid, nearB = Math.round(b / grid) * grid;
      triangles[offset] = nearA;
      triangles[offset + 1] = nearB;
      triangles[offset + 2] = a - nearA;
      triangles[offset + 3] = b - nearB;
      for (let k = 0; k < 3; k++) {
        triangles[offset + 16 + k] = inks[3 * inked[i] + k];
        for (let j = 0; j < 3; j++) triangles[offset + 4 * (j + 1) + k] = bends[9 * i + 3 * j + k];
      }
    }
    const [w, h] = camera.frame, scale = scaleAt(camera, 1);
    const scene = new Float32Array([
      width, height, camera.near, Math.min(camera.far, (2 - 2 ** -23) * 2 ** 127),
      ...camera.eye, camera.angle ? 1 : 0, ...camera.right, w / scale, ...camera.up, h / scale,
      ...camera.forward, lights.length,
      ...views.flatMap(({ camera: c, bias }) => [...c.matrix, ...c.eye, bias, ...c.forward, Number(c.angle > 0)]),
      ...(lights.length ? lights.flatMap(l => [
        ...l.toward, Number(l.mode === "Ambient"), ...l.color, l.intensity, ...(l.position ?? [0,0,0]), Number(!!l.position),
        l.angle ? Math.cos(l.angle * Math.PI / 360) : -1, l.start ?? 0, l.count ?? 0, l.sheet ?? 0,
      ]) : Array(16).fill(0)),
    ]);
    const inputs = [scene, triangles.slice(0, total * stride), Float32Array.from(slopes), spots, lists];
    return { code: program(palette, samples, views.length), buffers: inputs, images: palette.images.concat(palette.maps.map(m => m.depth)), mipmaps: !!palette.images.length };
  }
  return { triangle, finish, attributes };
}

function program(palette, offsets, views) {
  const n = offsets.length;
  return shaders(palette.programs) + `
${surfaceType}
struct Lamp {
  toward: vec3f, ambient: f32, color: vec3f, power: f32, origin: vec3f, local: f32,
  cone: f32, start: f32, maps: f32, sheet: f32,
}
struct Shadow { matrix: mat4x4f, eye: vec3f, bias: f32, forward: vec3f, local: f32 }
struct Scene {
  size: vec2f, near: f32, far: f32,
  eye: vec3f, perspective: f32, right: vec3f, spanX: f32, up: vec3f, spanY: f32,
  forward: vec3f, count: f32,
  ${palette.maps.length ? `maps: array<Shadow, ${views}>,` : ""}
  lights: array<Lamp>,
}
struct Triangle {
  nearer: vec2f, rest: vec2f, x: vec3f, face: f32, y: vec3f, objectID: f32, z: vec3f, style: f32, color: vec3f, opacity: f32,
  ${palette.uv ? "u: vec3f, v: vec3f, w: vec3f, pad: f32," : ""}
  ${palette.physical || palette.blend ? "roughness: f32, metal: f32, environment: f32, blend: f32," : ""}
}
struct Face { slopes: vec3f, id: f32 }
struct TileFace { heights: vec3f, face: u32, edges: vec3f, near: f32 }
@group(0) @binding(0) var<storage, read> scene: Scene;
@group(0) @binding(1) var<storage, read> triangles: array<Triangle>;
@group(0) @binding(2) var<storage, read> faces: array<Face>;
@group(0) @binding(3) var<storage, read> tileFaces: array<TileFace>;
@group(0) @binding(4) var<storage, read> lists: array<u32>;
@group(0) @binding(5) var image: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(6) var depths: texture_storage_2d<r32float, write>;
@group(0) @binding(7) var radiance: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var objectIDs: texture_storage_2d<r32float, write>;
${light.wgsl}
${palette.images.length ? "@group(0) @binding(9) var artSampler: sampler;" : ""}
${artwork(palette, 10)}
${visibility(palette.maps.length, palette.images.length ? 10 + palette.images.length : 9)}
const taps = array<vec2f, ${n}>(${offsets.map(([x,y]) => `vec2f(${x}, ${y})`).join(", ")});
fn depthOf(d: f32) -> f32 {
  return clamp(select(-d, 1.0 / d, scene.perspective > 0.0), scene.near, scene.far);
}
fn inside(spot: TileFace, slopes: vec3f, p: vec2f) -> bool {
  if (p.y < spot.heights.x || p.y >= spot.heights.z) { return false; }
  let ends = spot.edges + slopes * p.y;
  let other = select(ends.z, ends.y, p.y < spot.heights.y);
  return p.x >= min(ends.x, other) && p.x < max(ends.x, other);
}
fn gemmaNear(spot: TileFace, t: u32, corner: vec2f) -> f32 {
  let p = 2.0 * corner + 1.0;
  let unit = bitcast<f32>(bitcast<u32>(spot.near) & 0x7f800000u) / ${finer}.0;
  let rest = f32(bitcast<i32>(spot.face) >> 22u) * unit + dot(triangles[t].rest, p);
  return (spot.near + dot(triangles[t].nearer, p)) + rest;
}
fn gemmaStep(t: u32, by: vec2f) -> f32 {
  return 2.0 * dot(triangles[t].nearer + triangles[t].rest, by);
}
fn gemmaLevels(c: vec4f) -> vec4f {
  return floor(255.0 * clamp(c, vec4f(0.0), vec4f(1.0)) + 0.5) / 255.0;
}
${palette.physical ? physical(palette.images) : ""}
fn surface(t: Triangle, p: vec2f, near: f32) -> Surface {
  let q = vec3f(p, 1.0);
  let raw = vec3f(dot(q,t.x), dot(q,t.y), dot(q,t.z));
  let normal = raw / max(length(raw), 1e-30);
  let uv = p / scene.size;
  let depth = depthOf(near);
  let offset = scene.right * ((uv.x - 0.5) * scene.spanX) + scene.up * ((0.5 - uv.y) * scene.spanY);
  let position = scene.eye + scene.forward * depth + offset * select(1.0, depth, scene.perspective > 0.0);
  let color = ${palette.images.length ? "t.color * artwork(t, q).rgb" : "t.color"};
  var light = vec3f(0.0);
  ${palette.physical ? `let view = select(-scene.forward, normalize(scene.eye - position), scene.perspective > 0.0);
  var reflectionLight = reflection(t, view, normal, color);` : ""}
  for (var i = 0u; i < u32(scene.count); i++) {
    let lamp = scene.lights[i];
    var toward = lamp.toward;
    var power = lamp.power;
    if (lamp.local > 0.0) {
      let ray = lamp.origin - position;
      let d2 = max(1e-6, dot(ray, ray));
      toward = ray * inverseSqrt(d2);
      power /= d2;
      if (lamp.cone > 0.0) {
        power *= smoothstep(lamp.cone, mix(lamp.cone, 1.0, 0.15), dot(toward, lamp.toward));
      }
    }
    ${palette.maps.length ? "power *= visibility(lamp, position, normal, toward);" : ""}
    ${palette.physical ? `if (t.roughness >= 0.0 && lamp.ambient == 0.0) {
      reflectionLight += lamp.color * power * brdf(t, normal, toward, view, color);
      continue;
    }` : ""}
    light += lamp.color * power * select(max(0.0, dot(normal, toward)), 1.0, lamp.ambient > 0.0);
  }
  return Surface(color, color * light${palette.physical ? " + reflectionLight" : ""}, normal, position, depth, uv, coordinates(t, q), u32(t.face), u32(t.objectID));
}

fn paintSurface(t: u32, p: vec2f, near: f32) -> vec3f {
  let s = surface(triangles[t], p, near);
  return gemmaShade(u32(triangles[t].style) / 32u, s);
}
${palette.blend ? transparency : ""}
@compute @workgroup_size(8, 8)
fn gemmaRender(@builtin(global_invocation_id) id: vec3u) {
  let size = vec2u(scene.size);
  if (any(id.xy >= size)) { return; }
  let pixel = vec2f(id.xy);
  let tile = (id.y / ${tile}u) * ((size.x + ${tile - 1}u) / ${tile}u) + id.x / ${tile}u;
  let corner = vec2f(id.xy % ${tile}u) - ${tile / 2}.0;
  var winner: array<u32, ${n}>;
  var closest: array<f32, ${n}>;
  for (var j = lists[tile]; j < lists[tile + 1u]; j++) {
    let spot = tileFaces[j];
    if (corner.y + 1.0 <= spot.heights.x || corner.y >= spot.heights.z) { continue; }
    let face = faces[spot.face & 0x3fffffu];
    let t = u32(face.id);
    let middle = gemmaNear(spot, t, corner);
    for (var k = 0; k < ${n}; k++) {
      let p = corner + taps[k];
      if (!inside(spot, face.slopes, p)) { continue; }
      ${palette.blend ? "if (triangles[t].blend != 0.0) { continue; }" : ""}
      let d = middle + gemmaStep(t, taps[k] - 0.5);
      if (winner[k] == 0u || d > closest[k]) {
        ${palette.alpha ? "if (triangles[t].opacity * artwork(triangles[t], vec3f(pixel + taps[k], 1)).a < 0.5) { continue; }" : ""}
        closest[k] = d;
        winner[k] = t;
      }
    }
  }
  let depth = select(scene.far, depthOf(closest[${n >> 1}]), winner[${n >> 1}] != 0u);
  textureStore(depths, id.xy, vec4f(depth));
  textureStore(objectIDs, id.xy, vec4f(triangles[winner[${n >> 1}]].objectID));
  var rgb = vec3f(0.0);
  var covered = 0.0;
  ${palette.blend ? `for (var k = 0; k < ${n}; k++) {
    let pixelColor = over(tile, pixel + taps[k], corner, taps[k], winner[k], closest[k]);
    rgb += pixelColor.rgb;
    covered += pixelColor.a;
  }` : `
  for (var k = 0; k < ${n}; k++) {
    let t = winner[k];
    if (t == 0u) { continue; }
    var sum = taps[k];
    var count = 1.0;
    for (var other = k + 1; other < ${n}; other++) {
      if (winner[other] == t) {
        sum += taps[other];
        count += 1.0;
        winner[other] = 0u;
      }
    }
    let middle = sum / count;
    rgb += count * paintSurface(t, pixel + middle, closest[k] + gemmaStep(t, middle - taps[k]));
    covered += count;
  }`}
  let result = rgb / max(1e-7, covered);
  let alpha = covered / ${n}.0;
  textureStore(radiance, id.xy, pictureOf(vec4f(clamp(result, vec3f(-65504), vec3f(65504)), alpha)));
  textureStore(image, id.xy, gemmaLevels(vec4f(displayRGB(result), alpha)));
}`;
}
