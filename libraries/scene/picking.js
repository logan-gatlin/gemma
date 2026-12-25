import { readBuffer } from "@gemma/core";
import { compute, draw, drawn as looks, goOn, order } from "@gemma/graphics/pass.js";
import { arrived, farthest, matrixOf, stageOf } from "./painting.js";
import { drawn, sceneView } from "./shadows.js";
import { standard } from "./shapes.js";
import { arrange } from "./things.js";
import { scaleAt, unproject } from "./view.js";
import { picking } from "./wgsl.js";

const { max, min } = Math, widest = 8192, none = new Float32Array(new SharedArrayBuffer(112));

function traced(camera, things, last, { width, height, share, area }) {
  const [w, h] = camera.frame.map(n => n * share), scene = arrange(things, last, standard, camera, depth => share * scaleAt(camera, depth));
  return draw({
    width, height, targets: { depth: "r32f", which: "rg32f" }, codes: [picking], tables: [scene.things, none, none], sheet: null, samples: 1, clear: [0, 0],
    images: scene.parts.map(({ art }) => art),
    views: [{ area, values: sceneView(matrixOf(camera, scene), camera, 0, { width: w, height: h }, min(camera.far, farthest)) }],
    parts: scene.parts.map((part, i) => ({ ...drawn(part), code: 0, images: [i, null], solid: stageOf(part, "gemmaPick") })),
  });
}

export function pick(camera, things, spot) {
  const share = min(1, widest / max(...camera.frame)), objects = arrived(things);
  const { depth, which } = traced(camera, objects, looks.last, {
    width: 1, height: 1, share, area: [...spot.map(n => 0.5 - n * share), ...camera.frame.map(n => n * share)],
  });
  looks.last = objects;
  order(depth);
  order(which);
  goOn(true);
  return { camera, spot, depth, which };
}

export function hitOf({ camera, spot, depth, which }) {
  const [id, copy] = readBuffer(which, "rg32f");
  return id ? { object: id - 1, copy, position: unproject(camera, spot, readBuffer(depth, "r32f")[0]), over: true } : null;
}

const marking = ([r, g, b]) => `@group(0) @binding(0) var<storage, read> hit: vec4f;
@group(0) @binding(1) var marked: texture_storage_2d<rgba16float, write>;
@group(0) @binding(2) var picture: texture_2d<f32>;
@group(0) @binding(3) var which: texture_2d<f32>;
fn isHit(p: vec2i) -> bool {
  let size = vec2i(textureDimensions(which));
  return all(p >= vec2i(0)) && all(p < size) && all(textureLoad(which, p, 0).xy == hit.xy);
}
@compute @workgroup_size(8, 8)
fn main(@builtin(global_invocation_id) id: vec3u) {
  if (any(id.xy >= textureDimensions(marked))) { return; }
  let p = vec2i(id.xy);
  var c = textureLoad(picture, p, 0);
  if (isHit(p)) {
    var edge = false;
    for (var k = 0; k < 25; k++) { edge |= !isHit(p + vec2i(k % 5, k / 5) - 2); }
    c = mix(c, vec4f(${r}, ${g}, ${b}, 1), select(0.45, 1.0, edge));
  }
  textureStore(marked, id.xy, c);
}`;
export function mark(picture, camera, things, { object, copy }, color) {
  const { width, height } = picture.texture;
  const { which } = traced(camera, things, null, { width, height, share: height / camera.frame[1], area: undefined });
  return compute({ width, height, code: marking(color), buffers: [Float32Array.of(object + 1, copy, 0, 0)], images: [picture, which], targets: { marked: "rgba16f" } }).marked;
}
