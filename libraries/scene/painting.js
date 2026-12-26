import { memo, vectors } from "@gemma/core";
import { draw, drawn as looks, isThere, onTheirWay } from "@gemma/graphics/pass.js";
import { cornering } from "./corners.js";
import { previews } from "./preview.js";
import { program, shaded } from "./shades.js";
import { isAmbient } from "./shapes.js";
import { drawn, shadowsOf, sceneView } from "./shadows.js";
import { seenIn } from "./seen.js";
import { hazeOf } from "./sky.js";
import { arrange, lit } from "./things.js";
import { depthMatrix, scaleAt } from "./view.js";
import { gather, measuring } from "./wgsl.js";

const { cos, max, min, PI, tan } = Math;
export const farthest = (2 - 2 ** -23) * 2 ** 127;
const nearest = 1e-12, brightness = 400 ** 2;

function lampsOf(lamps, firsts, eye) {
  const data = new Float32Array(new SharedArrayBuffer(64 * max(1, lamps.length)));
  lamps.forEach((lamp, i) => {
    const { toward = [0, 0, 0], color, intensity, position, cone = 360, size = 0, corners = true } = lamp, [first = 0, count = 0] = firsts.get(lamp) ?? [];
    data.set([
      ...toward, isAmbient(lamp) && 1 + !!lamp.image, ...color.map(lit), position ? intensity * brightness : intensity,
      ...(position ? vectors.minus(position, eye) : [0, 0, 0]), Number(!!position), isAmbient(lamp) ? Number(corners) : cos(cone * PI / 360), first, count, position ? size / 2 : tan(size * PI / 360),
    ], 16 * i);
  });
  return data;
}

export function matrixOf(camera, { span: [low, high], guessed }) {
  const { near, far, eye, angle } = camera;
  if (angle) return depthMatrix(camera, eye, max(near, nearest), high > far ? far : Infinity);
  const pad = low <= high ? (high - low) * (guessed ? 1 : 1e-3) + 1e-6 * high : 0, start = max(near, low - pad), end = min(far, high + pad);
  return depthMatrix(camera, eye, ...start < end ? [start, end] : [near, far]);
}

const stored = memo(numbers => Float32Array.from(numbers));

const picturesOf = ({ image, shader } = {}) => [image, ...shader?.images.map(({ picture }) => picture) ?? []].filter(Boolean);
export function arrived(objects) {
  const waits = onTheirWay(objects.flatMap(thing => picturesOf(thing?.material)));
  if (!waits.size) return objects;
  return objects.map((thing, i) => {
    if (!picturesOf(thing?.material).some(picture => waits.has(picture))) return thing;
    const last = looks.last?.[i];
    return last && picturesOf(last.material).every(isThere) ? { ...thing, material: last.material } : null;
  });
}

export const stageOf = (part, stage) => stage + (part.wires ? "Line" : part.cut ? "Cut" : "");
export function paint(camera, size, things, lamps, shader, called) {
  const { eye } = camera, far = min(camera.far, farthest), share = size.height / camera.frame[1];
  const objects = arrived(things), scene = arrange(objects, looks.last, shader, camera, depth => share * scaleAt(camera, depth), { least: size.least, called });
  const { sheet, sights, firsts } = shadowsOf(objects, scene, lamps, camera);
  looks.last = objects;
  const matrix = matrixOf(camera, scene), tables = [scene.things, lampsOf(lamps, firsts, eye), sights], seen = seenIn(scene, [{ values: matrix, points: max(size.width, camera.frame[0]) }]);
  const across = size => ({ width: size.width, height: size.height, tables, views: [{ values: sceneView(matrix, camera, lamps.length, size, far) }], picks: seen.picks });
  const images = [sheet], codes = [], shaders = [], at = (list, item) => list.includes(item) ? list.indexOf(item) : list.push(item) - 1;
  const placed = pictures => pictures.map(picture => picture && at(images, picture));
  const [sky, ...more] = lamps.filter(isAmbient).map(({ image }) => image).filter(Boolean);
  if (more.length) throw "Only one light can have a picture. Mix the pictures first";
  const corners = lamps.some(lamp => isAmbient(lamp) && lamp.corners !== false && lamp.intensity > 0) && scene.parts.some(part => !part.clear && !part.wires) ? cornering : null;
  const { image } = draw({
    ...across(size), images, targets: { image: "rgba16f" }, gather, corners, sheet: 0, around: placed(sky ? [sky, hazeOf(sky)] : [null, null]), samples: 4, clear: [0],
    parts: scene.parts.map(part => ({
      ...drawn(seen, part), code: at(codes, part.shader.source), own: at(shaders, part.shader), images: placed([part.art]),
      ...(!part.clear && { solid: part.bare ? "gemmaPaintShadow" : stageOf(part, "gemmaPaint"), ...((corners || sheet && !part.cut) && !part.wires && { ahead: part.cut ? "gemmaAheadCut" : null }) }),
      ...((part.faint || part.soft && part.art) && { layer: part.wires ? "gemmaLayLine" : "gemmaLay" }),
    })),
    codes: codes.map(code => shaded(program(code))),
    own: shaders.map(({ numbers, images, lists }) =>
      ({ numbers: Float32Array.from(numbers), images: placed(images.map(({ picture }) => picture ?? null)), lists: lists.map(({ numbers }) => stored(numbers)) })),
  });
  const solids = scene.parts.filter(part => !part.clear);
  const maps = size => draw({
    ...across(size), images: solids.map(({ art }) => art), targets: { depthMap: "r32f", objectMap: "r32f" }, codes: [measuring], sheet: null, samples: 1,
    clear: [far, 0], previews: previews(far),
    parts: solids.map((part, i) => ({ ...drawn(seen, part), code: 0, images: [i], solid: stageOf(part, "gemmaMeasure") })),
  });
  return { image, maps };
}
