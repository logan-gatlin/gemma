import type { Numbers, Size, Transform, Vector3, Vector4 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { draw, type Inner } from "@gemma/graphics/pass.ts";
import { fitShadows, type Room } from "./shadow-fit.ts";
import { seenIn, type Seen } from "./seen.ts";
import { sameList, type Arranged, type Objects, type Part } from "./things.ts";
import { aim, createCamera, depthMatrix, type Camera, type Setting } from "./view.ts";
import { casting, packing } from "./wgsl.ts";
import { placedOf, type Solid } from "./copies.ts";
import type { Light } from "./shapes.ts";

interface Caster extends Light { readonly toward: Vector3 }
interface Lamp extends Caster { readonly position: Vector3 }
interface Sight extends Pick<Setting, "lens" | "position" | "target"> { readonly angle?: number; readonly height?: number; readonly far: number; readonly margin: number; readonly soft: number; readonly spread: number }
interface Laid extends ReturnType<typeof viewOf> { readonly layer: number; readonly area: Vector4; readonly told: string }
interface Entry { readonly told: readonly string[]; readonly objects: Objects; readonly sheet: Inner }
const { abs, atan, ceil, floor, hypot, log2, max, min, PI, round, tan } = Math, { dot, minus, mix, plus, times } = vectors;
const sides: readonly Vector3[] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]], room = 2048, sheets = 32, fewest = 64, row = 32, usual = 0.05, widest = 0.15, grid = 32, crowd = 128, start = 1e-5;
export const none = new Float32Array(new SharedArrayBuffer(4 * row));
const cache = new WeakMap<object, readonly Entry[]>(), radians = PI / 180;

const samePlace = (a: Transform | undefined, b: Transform | undefined) => a === b || !!a && !!b && (["origin", "x", "y", "z"] as const).every(key => sameList(a[key], b[key]));
function sameThing(a: Solid | null, b: Solid | null) {
  if (a === b || !a || !b) return a === b;
  const [one, two] = [placedOf(a), placedOf(b)], [look, other] = [one.material, two.material];
  return one.geometry === two.geometry && samePlace(one.placement, two.placement) && (["image", "repeat", "alpha"] as const).every(key => look?.[key] === other?.[key]) && look?.tint[3] === other?.tint[3];
}

const marginFor = (soft: number) => min(widest, usual * 2 ** (max(0, ceil(2 * log2(0.3 * soft / usual))) / 2));
const isLamp = (light: Caster): light is Lamp => !!light.position, isRound = ({ cone = 360 }: Light) => cone > 170, isCaster = (light: Light): light is Caster => !!light.shadows && !!light.toward;
function roomOf(rooms: Numbers, first: number, count: number): Room {
  const middle = [0, 0, 0], reach = [0, 0, 0];
  for (let k = 0; k < 3; k++) {
    let low = Infinity, high = -Infinity;
    for (let at = 6 * first + k; at < 6 * (first + count); at += 6) {
      low = min(low, rooms[at] - rooms[at + 3]);
      high = max(high, rooms[at] + rooms[at + 3]);
    }
    middle[k] = (low + high) / 2;
    reach[k] = (high - low) / 2;
  }
  return { middle, reach };
}
const roomsOf = ({ parts, rooms }: Arranged) => parts.flatMap(({ first, instances, copies, flat }) => {
  const count = instances / copies, each = ceil(count / crowd);
  return Array.from({ length: ceil(count / each) }, (_, i): Room => ({ flat: flat && each === 1, ...roomOf(rooms, first + i * each, min(each, count - i * each)) }));
});

const aheadOf = ({ low, high }: Pick<Arranged, "low" | "high">, eye: Numbers) => hypot(...minus(mix(low, high, 0.5), eye)) + hypot(...minus(high, low)) / 2;
function even(n: number, size: number) {
  const step = 2 ** (floor(log2(size)) - 20);
  return round(n / step) * step;
}

function gapTo(rooms: readonly Room[], spot: Numbers) {
  let least = Infinity;
  for (const { middle, reach } of rooms) {
    const gap = hypot(...middle.map((n, k) => max(0, abs(n - spot[k]) - reach[k])));
    if (gap > 0) least = min(least, gap);
  }
  return least;
}

function lampViews(lamp: Lamp, scene: Arranged, rooms: readonly Room[], eye: Vector3) {
  const { position, toward, cone = 360, size = 0 } = lamp, around = isRound(lamp), margin = marginFor(size / 2 / gapTo(rooms, minus(position, eye))), inside = 1 - 4 * margin, half = tan((around ? 90 : cone) * PI / 360) / inside;
  const long = 1.01 * max(0.1, aheadOf(scene, minus(position, eye))), far = even(long, long);
  return (around ? sides : [times(toward, -1)]).map((axis): Sight => ({
    lens: "Perspective", position, target: plus(position, axis), angle: atan(half) / PI * 360, far, margin, soft: size / 2, spread: size / 2 / (start * far) / (2 * half),
  }));
}

function sunViews({ toward, size = 0 }: Caster, rooms: readonly Room[], camera: Camera, points: number) {
  const { eye } = camera, axes = aim([0, 0, 0], times(toward, -1), [0, 1, 0]);
  if (!axes) return [];
  const { right, up, forward } = axes, soft = tan(size / 2 * radians), margin = marginFor(soft);
  const { deep: [low, high], blur, fits } = fitShadows(rooms, camera, axes, soft), long = max(1e-3, 1.01 * (high - low));
  const far = even(long, long), base = even(low + dot(forward, eye), far);
  return fits.map((spans): Sight => {
    const wide = max(1e-3, ...spans.map(([low, high]) => high - low)), pad = 4 * min(blur, wide * margin / (1 - 4 * margin));
    const height = room * 2 ** (ceil(2 * log2((wide + pad) / (room - 2 * grid))) / 2), step = max(1, floor(grid * points / room)) * height / points;
    const [x, y] = spans.map(([low, high], k) => floor(((low + high) / 2 + dot([right, up][k], eye)) / step) * step);
    const position = plus(plus(times(right, x), times(up, y)), times(forward, base - 0.005 * far));
    return { lens: "Orthographic", position, target: plus(position, forward), height, far, margin, soft, spread: soft * far / height };
  });
}

function viewOf({ soft, spread, margin, far, ...settings }: Sight, points: number) {
  const near = far * start, camera = createCamera({ up: [0, 1, 0], frame: [points, points], clip: [near, far], angle: 0, height: 1, ...settings });
  return { camera, near, far, soft, spread, margin, levels: 1 + ceil(log2(margin * points)), points, point: (camera.angle ? 2 * tan(camera.angle * PI / 360) : camera.height) / points };
}

export const sceneView = (matrix: Numbers, camera: Camera, count: number, { width, height, least = 0 }: Size & { readonly least?: number }, far = camera.far) => Float32Array.of(
  ...matrix, ...camera.eye, Number(camera.angle > 0), ...camera.forward, count, width, height, camera.near, far, least, width, 0, 0);

export const drawn = ({ runs }: Seen, part: Part) => {
  const { vertex, columns, width, count, levels, instances, spots, each, wires, args, bare, fine, relief, wrapped } = part;
  return {
    vertex, constants: { gemmaCurved: Number(!!each), gemmaBare: Number(!!bare), gemmaBumpy: Number(!!(fine || relief)) }, columns: Object.values(columns), wide: width === 4, count, levels: levels?.map(({ index, count }) => ({ index, count })),
    instances, spots, each, wires, args, wrapped, copied: !!(spots || each), runs: runs.get(part) ?? [],
  };
};

const slotFor = (points: number) => 2 ** ceil(log2(points));
const viewsOf = (lamp: Light) => lamp.position ? isRound(lamp) ? 6 : 1 : 4;
const pointsOf = ({ detail = 1 }: Light) => max(fewest, round(room * min(1, detail)));
export function mostDetail(lamps: readonly Light[]) {
  const wants = lamps.filter(({ shadows }) => shadows).map(lamp => [viewsOf(lamp), pointsOf(lamp)]);
  let points = room;
  while (wants.reduce((sum, [many, own]) => sum + many * slotFor(min(own, points)) ** 2, 0) > sheets * room ** 2) points /= 2;
  return points / room;
}

const castersOf = ({ parts }: Arranged) => parts.filter(({ bare }) => !bare), hasVeils = (scene: Arranged) => castersOf(scene).some(({ veiled }) => veiled);
function laidOut(views: readonly ReturnType<typeof viewOf>[]) {
  const open = new Map<number, { readonly layer: number; at: number }>();
  let layers = 0;
  return views.map((view): Laid => {
    const { points, camera, far, levels } = view, slot = slotFor(points), across = room / slot;
    let spot = open.get(slot);
    if (!spot || spot.at === across ** 2) open.set(slot, spot = { layer: layers++, at: 0 });
    const at = spot.at++, { layer } = spot, area: Vector4 = [at % across * slot, floor(at / across) * slot, points, points];
    return { ...view, layer, area, told: JSON.stringify([camera.matrix, far, layer, area, levels]) };
  });
}
function cast(scene: Arranged, views: readonly Laid[], layers: number, eye: Vector3, { sheet, told }: Partial<Entry> = {}) {
  const { things } = scene, parts = castersOf(scene);
  const shown = views.map(({ camera, near, far, layer, area, levels, points, told: own }, i) =>
    ({ layer, area, levels, points, values: sceneView(depthMatrix(camera, eye, near, far), camera, 0, { width: points, height: points }), kept: own === told?.[i] })), seen = seenIn(scene, shown);
  return draw({
    width: room, height: room, layers, past: sheet, targets: { shadows: "depth32f" }, codes: [casting], gather: packing, tables: [things, none, none], sheet: null, samples: 1, clear: [],
    images: parts.map(part => part.art),
    views: shown, picks: seen.picks,
    parts: parts.map((part, i) => {
      const veil = part.wires ? "gemmaVeilLine" : "gemmaVeil";
      return {
        ...drawn(seen, part), code: 0, images: [i],
        ...(!part.clear && { solid: part.wires ? "gemmaCastLine" : part.cut ? "gemmaCast" : null }), ...(part.veiled && { ahead: veil, thin: veil }),
      };
    }),
  }).shadows;
}

const sheetsOf = (views: readonly Laid[]) => 1 + max(...views.map(view => view.layer));
function castFor(objects: Objects, scene: Arranged, views: readonly Laid[], eye: Vector3) {
  const [part] = scene.parts, key = (part.soup ?? part).columns.position ?? part.wires?.[0] ?? part, known = cache.get(key) ?? [], told = views.map(view => view.told), layers = sheetsOf(views) * (hasVeils(scene) ? 2 : 1);
  const still = known.filter(entry => entry.objects.length === objects.length && entry.objects.every((item, i) => sameThing(item, objects[i]))), found = still.find(entry => sameList(entry.told, told));
  if (found) return found.sheet;
  const last = still.find(entry => entry.sheet.texture.layers === layers && entry.told.length === told.length && entry.told.some((view, i) => view === told[i])), sheet = cast(scene, views, layers, eye, last);
  cache.set(key, [{ told, objects, sheet }, ...known.filter(entry => entry !== last).slice(0, 3)]);
  return sheet;
}

export function shadowsOf(objects: Objects, scene: Arranged, lamps: readonly Light[], camera: Camera) {
  const casting = castersOf(scene).length ? lamps.filter(isCaster) : [], { eye } = camera, firsts = new Map<Light, readonly [number, number]>(), views: ReturnType<typeof viewOf>[] = [];
  const rooms = casting.length ? roomsOf(scene) : [], most = room * mostDetail(casting);
  for (const lamp of casting) {
    const own = min(most, pointsOf(lamp)), made = isLamp(lamp) ? lampViews(lamp, scene, rooms, eye) : sunViews(lamp, rooms, camera, own);
    firsts.set(lamp, [views.length, made.length]);
    views.push(...made.map(view => viewOf(view, own)));
  }
  if (!views.length) return { sheet: null, sights: none, firsts };
  const placed = laidOut(views), sheet = castFor(objects, scene, placed, eye), below = hasVeils(scene) ? sheetsOf(placed) : 0, sights = new Float32Array(new SharedArrayBuffer(4 * row * views.length));
  placed.forEach(({ camera, near, far, margin, points, point, spread, layer, area: [left, top] }, i) => {
    sights.set([
      ...depthMatrix(camera, eye, near, far), ...minus(camera.eye, eye), point, ...camera.forward, Number(camera.angle > 0),
      left, top, layer, points, margin * points, spread * points, below,
    ], row * i);
  });
  return { sheet, sights, firsts };
}
