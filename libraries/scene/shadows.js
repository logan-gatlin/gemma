import { vectors } from "@gemma/core";
import { draw } from "@gemma/graphics/pass.js";
import { createCamera, depthMatrix } from "./view.js";
import { casting } from "./wgsl.js";

const { atan, ceil, floor, hypot, log2, max, min, PI, sqrt, tan } = Math, { minus, mix, plus, times } = vectors;
const sides = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], rim = 4, most = 8192;
const none = new Float32Array(new SharedArrayBuffer(112)), cache = new WeakMap();

const sameList = (a, b) => a === b || !!a && !!b && a.length === b.length && a.every((n, i) => n === b[i]);
const samePlace = (a, b) => a === b || !!a && !!b && ["origin", "x", "y", "z"].every(key => sameList(a[key], b[key]));
const sameThing = (a, b) => a === b || !!a && !!b && (a.geometry ?? a) === (b.geometry ?? b) && samePlace(a.placement, b.placement) &&
  a.material?.image === b.material?.image && a.material?.tint[3] === b.material?.tint[3];

function viewsOf(lamp, center, radius, size) {
  const point = lamp.mode === "Point", eye = lamp.position ?? plus(center, lamp.toward, 2 * radius);
  const far = 1.01 * (radius + hypot(...minus(center, eye))), near = far * 1e-5, reach = point ? size / (size + rim) : 1;
  return (point ? sides : [times(lamp.toward, -1)]).map(axis => {
    const camera = createCamera({
      eye, target: plus(eye, axis), up: [0, 1, 0], frame: [size, size], clip: [near, far],
      lens: lamp.position ? "Perspective" : "Orthographic", angle: point ? 360 / PI * atan(1 / reach) : lamp.angle, height: radius * 2.01,
    });
    return { camera, near, far, reach, pixel: (camera.angle ? 2 * tan(camera.angle * PI / 360) : camera.height) / size };
  });
}

export const sceneView = (matrix, camera, count, { width, height }, far = camera.far) => Float32Array.of(
  ...matrix, ...camera.eye, Number(camera.angle > 0), ...camera.forward, count, width, height, camera.near, far);

export const drawn = ({ vertex, columns, width, count, instances, first, spots, each, wires, args }) =>
  ({ vertex, columns: Object.values(columns), wide: width === 4, count, instances, first, spots, each, wires, args, copied: !!(spots || each) });

function cast(objects, { parts, things, low, high }, lamps, eye) {
  const center = plus(eye, mix(low, high, 0.5)), radius = max(0.1, hypot(...minus(high, low)) / 2);
  const total = lamps.reduce((sum, { mode }) => sum + (mode === "Point" ? sides.length : 1), 0);
  const across = ceil(sqrt(total)), size = min(total > 4 ? 1024 : 2048, 2 ** floor(log2(most / across)));
  const sheet = { width: across * size, height: ceil(total / across) * size };
  const views = lamps.flatMap(lamp => viewsOf(lamp, center, radius, size))
    .map((view, i) => ({ ...view, area: [i % across * size, floor(i / across) * size, size, size] }));
  const { shadows } = draw({
    ...sheet, targets: { shadows: "depth32f" }, codes: [casting], tables: [things, none, none], sheet: null, samples: 1, clear: [],
    images: parts.map(part => part.art), views: views.map(({ camera, near, far, area }) =>
      ({ area, values: sceneView(depthMatrix(camera, eye, near, far), camera, 0, { width: size, height: size }) })),
    parts: parts.map((part, i) => ({ ...drawn(part), code: 0, images: [i, null], solid: part.wires ? "gemmaCastLine" : part.cut ? "gemmaCast" : null })),
  });
  return { objects, lamps, views, shadows };
}

function castFor(objects, scene, lamps, eye) {
  const [{ columns, wires }] = scene.parts, key = columns.position ?? wires[0], known = cache.get(key) ?? [], told = JSON.stringify(lamps);
  let found = known.find(entry => entry.told === told && entry.guessed === scene.guessed && entry.objects.length === objects.length && entry.objects.every((item, i) => sameThing(item, objects[i])));
  if (!found) cache.set(key, [found = { told, guessed: scene.guessed, ...cast(objects, scene, lamps, eye) }, ...known.slice(0, 3)]);
  return found;
}

export function shadowsOf(objects, scene, lamps, eye) {
  const casting = scene.parts.length ? lamps.filter(({ shadows, mode }) => shadows && mode !== "Ambient") : [];
  if (!casting.length) return { sheet: null, sights: none, firsts: new Map() };
  const { views, shadows } = castFor(objects, scene, casting.map(({ mode, toward, position, angle }) => ({ mode, toward, position, angle })), eye);
  const sights = new Float32Array(new SharedArrayBuffer(112 * views.length)), firsts = new Map();
  views.forEach(({ camera, near, far, reach, pixel, area: [x, y, size] }, i) => sights.set([
    ...depthMatrix(camera, eye, near, far), ...minus(camera.eye, eye), pixel, ...camera.forward, Number(camera.angle > 0), x, y, size, reach,
  ], 28 * i));
  let first = 0;
  for (const lamp of casting) {
    const count = lamp.mode === "Point" ? sides.length : 1;
    firsts.set(lamp, [first, count]);
    first += count;
  }
  return { sheet: shadows, sights, firsts };
}
