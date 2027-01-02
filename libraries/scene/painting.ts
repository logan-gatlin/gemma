import type { Numbers, Picture, Size, Vector3 } from "@gemma/core";
import { memo, vectors } from "@gemma/core/internal.ts";
import { corner } from "@gemma/graphics/corner.ts";
import { foresee } from "@gemma/graphics/foresee.ts";
import { draw, drawn as past, isThere, onTheirWay, type Inner } from "@gemma/graphics/pass.ts";
import { packed } from "@gemma/graphics/program.ts";
import { cornering } from "./corners.ts";
import { program, uniforms } from "./shades.ts";
import { intensityOf, isAmbient, standard, type Light, type Shader } from "./shapes.ts";
import { drawn, shadowsOf, sceneView } from "./shadows.ts";
import { splats, splatting } from "./splats.ts";
import { seenIn } from "./seen.ts";
import { airs, hazeOf } from "./sky.ts";
import { arrange, lit, paintsOf, type Arranged, type Objects, type Part } from "./things.ts";
import { depthMatrix, scaleAt, type View } from "./view.ts";
import { casting, gather, measuring, packing, shading } from "./wgsl.ts";
import { geometryOf, isMesh, placedOf, recipeOf, type Solid } from "./copies.ts";
import { boxings, originOf } from "./moved.ts";
import { seatings, usings } from "./on-card.ts";

const { cos, max, min, PI, tan } = Math, looks = past as { last?: Objects };
export const farthest = (2 - 2 ** -23) * 2 ** 127;
const nearest = 1e-12, brightness = 400 ** 2;

function lampsOf(lamps: readonly Light[], firsts: ReadonlyMap<Light, readonly [number, number]>, eye: Vector3) {
  const data = new Float32Array(new SharedArrayBuffer(64 * max(1, lamps.length)));
  lamps.forEach((lamp, i) => {
    const { toward = [0, 0, 0], color, intensity, position, cone, size, corners } = lamp, [first = 0, count = 0] = firsts.get(lamp) ?? [];
    data.set([
      ...toward, isAmbient(lamp) ? 1 + Number(!!lamp.image) : 0, lit(color[0]), lit(color[1]), lit(color[2]), intensityOf(color, intensity) * (position ? brightness : 1),
      ...(position ? vectors.minus(position, eye) : [0, 0, 0]), Number(!!position), isAmbient(lamp) ? Number(corners) : cos(cone * PI / 360), first, count, position ? size / 2 : tan(size * PI / 360),
    ], 16 * i);
  });
  return data;
}

export function matrixOf(camera: View, { span: [low, high], guessed }: Pick<Arranged, "span" | "guessed">) {
  const { near, far, eye, angle } = camera;
  if (angle) return depthMatrix(camera, eye, max(near, nearest), high > far ? far : Infinity);
  const pad = low <= high ? (high - low) * (guessed ? 1 : 1e-3) + 1e-6 * high : 0, start = max(near, low - pad), end = min(far, high + pad);
  return start < end ? depthMatrix(camera, eye, start, end) : depthMatrix(camera, eye, near, far);
}

const stored = memo((numbers: Numbers) => Float32Array.from(numbers));

function paintsIn(thing: Solid | null | undefined) {
  return thing ? paintsOf(thing) : [];
}
function sourceOf(thing: Solid) {
  const geometry = geometryOf(thing);
  return isMesh(geometry) ? originOf(recipeOf(geometry)?.base ?? geometry) : geometry;
}
export function arrived(objects: Objects): Objects {
  const waits = onTheirWay(objects.flatMap(paintsIn));
  if (!waits.size) return objects;
  const known = looks.last ?? [], sources = new Map<object, Map<unknown, Solid>>();
  for (const item of known) if (item) {
    const source = sourceOf(item), { placement } = placedOf(item), own = sources.get(source) ?? new Map<unknown, Solid>();
    if (!own.has(placement)) own.set(placement, item);
    sources.set(source, own);
  }
  return objects.map((thing, i) => {
    if (!thing || !paintsIn(thing).some(picture => waits.has(picture))) return thing;
    const source = sourceOf(thing), own = sources.get(source), same = known[i];
    const last = own?.get(placedOf(thing).placement) ?? (same && sourceOf(same) === source ? same : own?.values().next().value);
    return last && paintsIn(last).every(isThere) ? { ...placedOf(thing), material: placedOf(last).material } : null;
  });
}

export const foreseePaint = () => foresee(() => [shading(program(standard.source)), measuring, casting, corner + packing, corner + gather, cornering, splatting, ...airs(), ...boxings, ...seatings, ...usings]);
export const stageOf = (part: Pick<Part, "wires" | "cut">, stage: string) => stage + (part.wires ? "Line" : part.cut ? "Cut" : "");
export function paint(camera: View, size: Size & { readonly least?: number }, things: Objects, lamps: readonly Light[], shader: Shader, called?: (index: number) => string) {
  const { eye } = camera, far = min(camera.far, farthest), share = size.height / camera.frame[1];
  const objects = arrived(things), scene = arrange(objects, looks.last, shader, camera, depth => share * scaleAt(camera, depth), { least: size.least, called });
  if (!scene.parts.length) lamps = [];
  const { sheet, sights, firsts } = shadowsOf(objects, scene, lamps, camera);
  looks.last = objects;
  const matrix = matrixOf(camera, scene), tables = [scene.things, lampsOf(lamps, firsts, eye), sights], seen = seenIn(scene, [{ values: matrix, point: 1 / (max(size.width / camera.frame[0], 1) * scaleAt(camera, 1)) }]);
  const across = (size: Size & { readonly least?: number }) => ({ width: size.width, height: size.height, tables, views: [{ values: sceneView(matrix, camera, lamps.length, size, far) }], picks: seen.picks });
  const images: (Picture | Inner | null)[] = [sheet], codes: string[] = [], shaders: Shader[] = [], at = <T>(list: T[], item: T) => list.includes(item) ? list.indexOf(item) : list.push(item) - 1;
  const placed = (picture: Picture | Inner | null | undefined) => picture ? at(images, picture) : null;
  const [sky, ...more] = lamps.filter(isAmbient).map(({ image }) => image).filter(image => !!image);
  if (more.length) throw "Only one light can have a picture. Mix the pictures first";
  const corners = lamps.some(lamp => isAmbient(lamp) && lamp.corners && intensityOf(lamp.color, lamp.intensity) > 0) && scene.parts.some(part => !part.clear && !part.wires) ? cornering : null;
  const sceneSize = across(size);
  const { image } = draw({
    ...sceneSize, images, targets: { image: "rgba16f" }, gather, corners, sheet: 0, around: sky ? [placed(sky), placed(hazeOf(sky))] : [null, null], samples: 4, clear: [0],
    parts: [...scene.parts.map(part => ({
      ...drawn(seen, part), code: at(codes, part.shader.source), own: at(shaders, part.shader), images: [part.art, part.fine, part.relief].map(placed),
      ...(!part.clear && { solid: part.bare ? "gemmaPaintShadow" : stageOf(part, "gemmaPaint"), ...((corners || sheet && !part.cut) && !part.wires && { ahead: part.cut ? "gemmaAheadCut" : null }) }),
      ...((part.faint || part.soft && part.art) && Object.fromEntries(["Lay", "Peel", "Blend"].map(stage => [stage.toLowerCase(), `gemma${stage}${part.wires ? "Line" : ""}`]))),
    })), ...scene.clouds.length ? [splats(scene, sceneSize.views[0].values, codes.length)] : []],
    codes: [...codes.map(code => shading(uniforms(program(code)).shader)), ...scene.clouds.length ? [splatting] : []],
    own: shaders.map(shader => {
      const { source, numbers, images, lists } = shader, made = program(source);
      return { numbers: packed(made, numbers, uniforms(made).numbers), images: images.map(({ picture }) => placed(picture)), lists: lists.map(({ numbers }) => stored(numbers)) };
    }),
  });
  const solids = scene.parts.filter(part => !part.clear);
  const maps = (size: Size) => draw({
    ...across(size), images: solids.map(({ art }) => art), targets: { depthMap: "r32f", objectMap: "r32f" }, codes: [measuring], sheet: null, samples: 1,
    clear: [far, 0],
    parts: solids.map((part, i) => ({ ...drawn(seen, part), code: 0, images: [i], solid: stageOf(part, "gemmaMeasure") })),
  });
  return { image, maps };
}
