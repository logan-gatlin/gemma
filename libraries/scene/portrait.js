import { vectors } from "@gemma/core";
import { boxOf, geometryOf, isMesh, recipeOf, reachOf } from "./copies.js";
import { breadth, dotsOf, dressed, told } from "./dots.js";
import { linesOf } from "./lines.js";
import { pointsOnCard } from "./on-card.js";
import { front, light, orbit } from "./orbit.js";
import { paint } from "./painting.js";
import { standard } from "./shapes.js";
import { createCamera } from "./view.js";

const { abs, exp, hypot, max, min } = Math, { plus, times } = vectors;
export const width = 320, height = 276;
export const calmed = (box, last, seconds) => !last ? box : box.map(([low, high], k) => {
  const [least, highest] = last[k], share = 1 - exp(-seconds);
  return [min(low, least + (low - least) * share), max(high, highest + (high - highest) * share)];
});
const pane = { width, height, rim: 14 }, least = 3, sharp = 2, calm = 16;
export const sized = ({ width, height }) => ({ width: Math.round(width * sharp), height: Math.round(height * sharp), least: 2 * sharp });

export function frameOf(box, eye, { width, height, rim } = pane, closest = 0) {
  if (!box?.every(([low]) => low < Infinity)) return { center: [0, 0, 0], half: [0, 0, 0], scale: 1 };
  const center = box.map(([low, high]) => (low + high) / 2), half = box.map(([low, high]) => (high - low) / 2);
  const across = eye === front ? half[0] : hypot(half[0], half[2]), tall = across * abs(eye.toward[1]) + half[1] * eye.up[1];
  const scale = min((width / 2 - rim) / max(across, closest), (height / 2 - rim) / max(tall, closest));
  return { center, half, scale: Number.isFinite(scale) ? scale : 1 };
}

const acrossOf = ({ base, laid }) => laid.sizes.longest * hypot(...(boxOf(base) ?? []).map(([low, high]) => high - low));

function specks({ base, laid, count }, width) {
  const middle = boxOf(base).map(([low, high]) => (low + high) / 2), { spots, faint, clear } = laid.drawn;
  const { position, color, opacity } = pointsOnCard({ position: Float32Array.from(middle), count: 1 }, spots, count), scale = new Float32Array(count).fill(width / breadth);
  return dressed({ position, scale, color, opacity: told(opacity, { faint, clear }) }, count, { box: laid.span(middle.map(n => [n, n])) });
}

function seen(thing, scale) {
  const geometry = geometryOf(thing), recipe = isMesh(geometry) && recipeOf(geometry);
  if (!recipe?.count || !(acrossOf(recipe) * scale < least)) return thing;
  return { ...thing, geometry: specks(recipe, least / scale) };
}

const thicknessOf = thing => thing.links ? linesOf(thing).thickness : thing.length ? dotsOf(thing).thickness : 0;
const closestTo = things => calm * min(breadth, ...things.map(thicknessOf));

export function portrait(things, view, options) {
  const { box = reachOf(things), ...room } = { ...pane, ...options };
  if (!box?.every(([low]) => low < Infinity)) return null;
  const eye = orbit(view), frame = frameOf(box, eye, room, closestTo(things)), { center, half, scale } = frame, reach = 2 * hypot(...half) || 1;
  const camera = createCamera({
    position: plus(center, eye.toward, reach), target: center, up: eye.up, lens: "Orthographic", height: room.height / scale, frame: [room.width, room.height], clip: [reach * 1e-3, 2 * reach],
  });
  const [a, b, c] = light, toward = plus(plus(times(eye.right, a), eye.up, b), eye.toward, c);
  const lamps = [{ toward, color: [1, 1, 1], intensity: 0.75 }, { color: [1, 1, 1], intensity: 0.2 }];
  const { image } = paint(camera, sized(room), things.map(thing => seen(thing, scale)), lamps, standard);
  return { picture: image, view, ...frame };
}
