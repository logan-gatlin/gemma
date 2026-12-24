import { vectors } from "@gemma/core";
import { draw } from "@gemma/graphics/pass.js";
import { previews } from "./preview.js";
import { shadowsOf, sceneView } from "./shadows.js";
import { arrange, lit } from "./things.js";
import { depthMatrix } from "./view.js";
import { gather, plain, shading } from "./wgsl.js";

const { cos, max, min, PI } = Math;
const farthest = (2 - 2 ** -23) * 2 ** 127, nearest = 1e-12, brightness = 4 ** 2;

function lampsOf(lamps, firsts, eye) {
  const data = new Float32Array(new SharedArrayBuffer(64 * max(1, lamps.length)));
  lamps.forEach((lamp, i) => {
    const { mode, toward, color, intensity, position, angle } = lamp, [first = 0, count = 0] = firsts.get(lamp) ?? [];
    data.set([
      ...toward, Number(mode === "Ambient"), ...color.map(lit), position ? intensity * brightness : intensity,
      ...(position ? vectors.minus(position, eye) : [0, 0, 0]), Number(!!position), angle ? cos(angle * PI / 360) : -1, first, count, 0,
    ], 16 * i);
  });
  return data;
}

function matrixOf(camera, [low, high]) {
  const { near, far, eye, angle } = camera;
  if (angle) return depthMatrix(camera, eye, max(near, nearest), high > far ? far : Infinity);
  const pad = low <= high ? (high - low) * 1e-3 + 1e-6 * high : 0, start = max(near, low - pad), end = min(far, high + pad);
  return depthMatrix(camera, eye, ...start < end ? [start, end] : [near, far]);
}

export function paint(camera, size, objects, lamps, source) {
  const { eye } = camera, far = min(camera.far, farthest), scene = arrange(objects, source, camera);
  const { sheet, sights, firsts } = shadowsOf(objects, scene, lamps, eye);
  const views = [{ values: sceneView(matrixOf(camera, scene.span), camera, lamps.length, size, far) }];
  const shared = { ...size, tables: [scene.things, lampsOf(lamps, firsts, eye), sights], views };
  const images = [sheet], codes = [], at = (list, item) => list.includes(item) ? list.indexOf(item) : list.push(item) - 1;
  const drawn = ({ columns, width, count, instances, first }) => ({ columns: Object.values(columns), wide: width === 4, count, instances, first });
  const { image } = draw({
    ...shared, images, targets: { image: "rgba16f" }, gather, sheet: 0, samples: 4, clear: [0],
    parts: scene.parts.map(part => ({
      ...drawn(part), code: at(codes, part.shader), images: [part.art, part.around].map(picture => picture && at(images, picture)),
      ...(!part.clear && { solid: part.art || part.faint ? "gemmaPaintCut" : "gemmaPaint" }),
      ...((part.faint || part.soft && part.art) && { layer: "gemmaLay" }),
    })),
    codes: codes.map(shading),
  });
  const solids = scene.parts.filter(part => !part.clear);
  const maps = draw({
    ...shared, images: solids.map(({ art }) => art), targets: { depth: "r32f", ids: "r32f" }, codes: [plain], sheet: null, samples: 1,
    clear: [far, 0], previews: previews(far),
    parts: solids.map((part, i) => ({ ...drawn(part), code: 0, images: [i, null], solid: part.art || part.faint ? "gemmaMeasureCut" : "gemmaMeasure" })),
  });
  return { image, ...maps };
}
