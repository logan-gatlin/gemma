import type { Picture, Size, Vector2, Vector3, Vector4 } from "@gemma/core";
import { compute, draw, drawn as past, goOn, order, widest } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { arrived, farthest, matrixOf, stageOf } from "./painting.ts";
import { seenIn } from "./seen.ts";
import { drawn, none, sceneView } from "./shadows.ts";
import { placeIn, sizesOf, standard, thingsOf, type Wired } from "./shapes.ts";
import { arrange, type Objects } from "./things.ts";
import { scaleAt, unproject, type View } from "./view.ts";
import { landmarks, picking } from "./wgsl.ts";

interface Aim extends Size { readonly share: number; readonly area?: Vector4; readonly called?: (index: number) => string }
export type Pick = ReturnType<typeof pick>;
export interface Hit { readonly objectNumber: number; readonly item: number; readonly copy: number; readonly position: Vector3; readonly over: true }
const { max, min } = Math, looks = past as { last?: Objects };

function aimed(camera: View, things: Objects, last: Objects | null | undefined, { width, height, share, area, called }: Aim, corners = false) {
  const [w, h] = camera.frame.map(n => n * share), scene = arrange(things, last, standard, camera, depth => share * scaleAt(camera, depth), { called });
  if (corners) scene.parts = scene.parts.map(part => part.soup ? { ...part, ...part.soup, levels: undefined } : part);
  const views = [{ area, values: sceneView(matrixOf(camera, scene), camera, 0, { width: w, height: h }, min(camera.far, farthest)) }], seen = seenIn(scene, views);
  return {
    width, height, tables: [scene.things, none, none], sheet: null, samples: 1,
    images: scene.parts.map(({ art }) => art),
    views, picks: seen.picks,
    parts: scene.parts.map((part, i) => ({ ...drawn(seen, part), code: 0, images: [i], solid: stageOf(part, "gemmaPick") })),
  };
}

function traced(camera: View, things: Objects, last: Objects | null | undefined, aim: Aim) {
  return draw({ ...aimed(camera, things, last, aim), targets: { depth: "r32f", which: "rg32f" }, codes: [picking], clear: [0, 0] });
}

export function landmarkMap(camera: View, things: Objects, size: Size) {
  return draw({
    ...aimed(camera, arrived(things), null, { ...size, share: size.height / camera.frame[1] }, true),
    targets: { depth: "r32f", which: "rg32f", slope: "rg32f", corner: "rg32f" }, codes: [landmarks], clear: [0, 0, 0, -1],
  });
}

export function pick(camera: View, rows: Wired, spot: Vector2, called: (index: number) => string) {
  const share = min(1, widest() / max(...camera.frame)), objects = arrived(thingsOf(rows));
  const { depth, which } = traced(camera, objects, looks.last, {
    width: 1, height: 1, share, called, area: [0.5 - spot[0] * share, 0.5 - spot[1] * share, camera.frame[0] * share, camera.frame[1] * share],
  });
  looks.last = objects;
  order(depth);
  order(which);
  goOn(true);
  return { camera, spot, depth, which, sizes: sizesOf(rows) };
}

export function hitOf({ camera, spot, depth, which, sizes }: Pick): Hit | null {
  const [id, copy] = columnOf(which, "rg32f");
  if (!id) return null;
  const [objectNumber, item] = placeIn(sizes, id - 1);
  return { objectNumber, item, copy, position: unproject(camera, spot, columnOf(depth, "r32f")[0]), over: true };
}

const marking = ([r, g, b]: Vector3) => `@group(0) @binding(0) var<storage, read> hit: vec4f;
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
export function mark(picture: Picture, camera: View, rows: Wired, { objectNumber, item, copy }: Hit, color: Vector3) {
  const { width, height } = picture, id = sizesOf(rows.slice(0, objectNumber)).reduce((sum, size) => sum + size, item + 1);
  const { which } = traced(camera, thingsOf(rows), null, { width, height, share: height / camera.frame[1], area: undefined });
  return compute({ width, height, code: marking(color), buffers: [Float32Array.of(id, copy, 0, 0)], images: [picture, which], targets: { marked: "rgba16f" } }).marked;
}
