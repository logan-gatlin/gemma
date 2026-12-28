import type { Bounds, Mesh, Size, Vector2, Vector3 } from "@gemma/core";
import { vectors } from "@gemma/core/internal.ts";
import { boxOf, isMesh, placedOf, reachOf, recipeOf, type Solid } from "./copies.ts";
import { breadth, dotsOf, dressed, told } from "./dots.ts";
import { linesOf } from "./lines.ts";
import { pointsOnCard } from "./on-card.ts";
import { front, light, orbit, type Eye } from "./orbit.ts";
import { paint } from "./painting.ts";
import { lights, standard } from "./shapes.ts";
import { cameras, viewOf } from "./view.ts";
import { three } from "@gemma/graphics/matrices.ts";
import type { Recipe } from "./laid.ts";

interface Pane extends Size { readonly rim: number }
const { abs, exp, hypot, max, min } = Math, { plus, times } = vectors;
export const width = 320, height = 276;
export const calmed = (box: Bounds, last: Bounds | null | undefined, seconds: number): Bounds => !last ? box : three(k => {
  const [low, high] = box[k], [least, highest] = last[k], share = 1 - exp(-seconds);
  return [min(low, least + (low - least) * share), max(high, highest + (high - highest) * share)];
});
const pane: Pane = { width, height, rim: 14 }, least = 3, sharp = 2, calm = 16;
export const sized = ({ width, height }: Size) => ({ width: Math.round(width * sharp), height: Math.round(height * sharp), least: 2 * sharp });

const isSeen = (box: Bounds | null | undefined): box is Bounds => !!box?.every(([low]) => low < Infinity);
export function frameOf(box: Bounds | null | undefined, eye: Eye, { width, height, rim }: Pane = pane, closest = 0): { readonly center: Vector3; readonly half: Vector3; readonly scale: number } {
  if (!isSeen(box)) return { center: [0, 0, 0], half: [0, 0, 0], scale: 1 };
  const center = three(k => (box[k][0] + box[k][1]) / 2), half = three(k => (box[k][1] - box[k][0]) / 2);
  const across = eye === front ? half[0] : hypot(half[0], half[2]), tall = across * abs(eye.toward[1]) + half[1] * eye.up[1];
  const scale = min((width / 2 - rim) / max(across, closest), (height / 2 - rim) / max(tall, closest));
  return { center, half, scale: Number.isFinite(scale) ? scale : 1 };
}

function specks({ laid, count }: Recipe<Mesh>, box: Bounds, width: number) {
  const middle = three(k => (box[k][0] + box[k][1]) / 2), { spots, faint, clear } = laid.drawn;
  const { position, color, opacity } = pointsOnCard({ position: Float32Array.from(middle), count: 1 }, spots, count), scale = new Float32Array(count).fill(width / breadth);
  return dressed({ position: told(position, { box: laid.span(three(k => [middle[k], middle[k]])) }), scale, color, opacity: told(opacity, { faint, clear }) }, count);
}

function seen(thing: Solid, scale: number): Solid {
  const { geometry, ...rest } = placedOf(thing), recipe = isMesh(geometry) ? recipeOf(geometry) : null, box = recipe?.count ? boxOf(recipe.base) : null;
  if (!recipe || !box || !(recipe.laid.sizes.longest * hypot(...box.map(([low, high]) => high - low)) * scale < least)) return thing;
  return { ...rest, geometry: specks(recipe, box, least / scale) };
}

const solids = 100_000;
export const onlyAsDots = ({ length }: { readonly length: number }) => length > solids;
const thicknessOf = (thing: Solid) => "links" in thing ? linesOf(thing).thickness : "length" in thing && thing.length ? dotsOf(thing).thickness : 0;
const closestTo = (things: readonly Solid[]) => calm * min(breadth, ...things.map(thicknessOf));

export function studio(things: readonly Solid[], view: Vector2, options?: Partial<Pane> & { readonly box?: Bounds | null }) {
  const { box = reachOf(things), ...room } = { ...pane, ...options };
  if (!isSeen(box)) return null;
  const eye = orbit(view), frame = frameOf(box, eye, room, closestTo(things)), { center, half, scale } = frame, reach = 2 * hypot(...half) || 1;
  const camera = viewOf(cameras.from({
    position: plus(center, eye.toward, reach), target: center, up: eye.up, lens: "Orthographic", height: room.height / scale, frame: [room.width, room.height], clip: [reach * 1e-3, 2 * reach],
  }));
  const [a, b, c] = light, toward = plus(plus(times(eye.right, a), eye.up, b), eye.toward, c);
  const lamps = [lights.from({ toward, intensity: 0.75 }), lights.from({ intensity: 0.2 })];
  return { camera, lamps, frame, room };
}

export function portrait(things: readonly Solid[], view: Vector2, options?: Partial<Pane> & { readonly box?: Bounds | null }) {
  const pose = studio(things, view, options);
  if (!pose) return null;
  const { camera, lamps, frame, room } = pose;
  const { image } = paint(camera, sized(room), things.map(thing => seen(thing, frame.scale)), lamps, standard);
  return { picture: image, view, ...frame };
}
