import { createMesh, union } from "@gemma/core";
import { bounds, drawing } from "@gemma/graphics";
import { copiedDots, dotsOf, enough } from "./dots.js";
import { copiedLines, linesOf } from "./lines.js";
import { numbersOf } from "./moved.js";
import { crowd, drawnAt, faultOf, isFrames, placesOf, withoutGaps } from "./places.js";
import { added, merged, product, Recipe, recipeFor, row, rowOf, spanOf, still, transformAt, withCopies } from "./recipe.js";
import { meshBox, once } from "./surface.js";

const { max, min } = Math, most = 1_000_000, mostDrawings = 10_000;

export const isMesh = value => value?.mesh !== undefined;
export const geometryOf = thing => thing.geometry ?? thing;

export function copiesOf(shape) {
  if (shape.union) return union(...shape.union.map(copiesOf));
  return isMesh(shape) ? withCopies(shape.mesh) : shape.items || shape.fields?.geometry || shape.fields?.links ? shape : drawing();
}

const recipes = new WeakMap();
export const recipeOf = mesh => recipes.get(mesh);

const flatBox = once(drawing => {
  const box = bounds(drawing);
  return box && [[box[0], box[2]], [box[1], box[3]], [0, 0]];
});
const spanned = once(recipe => spanOf(boxOf(recipe.base), recipe.rows));
const snug = once(recipe => spanOf(boxOf(recipe.base), recipe.rows, numbersOf(recipe.base, "position")));
export function boxOf(original) {
  if (!isMesh(original)) return original.layers ? flatBox(original) : (original.links ? linesOf : dotsOf)(original).box;
  const recipe = recipeOf(original);
  return recipe ? spanned(recipe) : original.vertices ? meshBox(original) : null;
}

function boxAt(thing, tight) {
  const geometry = geometryOf(thing), recipe = recipeOf(geometry), { placement } = thing;
  if (!placement) return tight && recipe ? snug(recipe) : boxOf(geometry);
  const { base, rows } = recipe ?? { base: geometry, rows: still };
  return spanOf(boxOf(base), product(rowOf(placement), rows), tight && isMesh(base) && base.vertices ? numbersOf(base, "position") : undefined);
}
export const reachOf = (things, tight = false) => things.map(thing => boxAt(thing, tight)).filter(Boolean).reduce((all, box) =>
  all ? all.map(([low, high], axis) => [min(low, box[axis][0]), max(high, box[axis][1])]) : box, null);

export const holds = ["Origin", "Middle", "Base"];
export function anchorOf(things, held) {
  const box = held === "Origin" ? null : reachOf(things, true);
  if (!box) return [0, 0, 0];
  const middle = box.map(([low, high]) => (low + high) / 2);
  return held === "Base" ? middle.with(1, box[1][0]) : middle;
}

function flatCopies(original, places, held) {
  const recipe = recipeFor(original, null, places, () => anchorOf([original], held)), { rows } = recipe, layers = [];
  for (let at = 0; at < rows.length; at += row)
    layers.push(...drawnAt(original, transformAt(rows, at), rows.slice(at + 16, at + row), rows[at + 3]));
  return { copies: { layers }, extent: spanned(recipe) };
}

function meshFrom(attributes, recipe, made = {}) {
  const copies = createMesh({ ...attributes, ...added }, () => {
    made.broken = true;
    const columns = merged(recipe);
    made.broken = false;
    return columns;
  }, recipe.base.vertices * recipe.count, [], { outlives: () => recipe.rows && [recipe.base] });
  recipes.set(copies, recipe);
  return copies;
}
const meshCopies = (thing, places, anchor, made) => {
  const original = geometryOf(thing);
  return meshFrom(original.mesh, recipeFor(original, recipeOf(original), places, anchor, thing.placement), made);
};
export function copiesAt(copies, rows) {
  const { base, each, count } = recipeOf(copies);
  return meshFrom(copies.mesh, new Recipe(base, each, count, () => rows));
}

function tableCopies(thing, places, anchor) {
  const geometry = geometryOf(thing), { placement } = thing;
  const { drawn, count, rows } = recipeFor(geometry, null, places, anchor, placement);
  return (geometry.links ? copiedLines : copiedDots)(geometry, drawn, rows, count);
}

function solidCopies(original, places, held) {
  const things = (Array.isArray(original) ? original : [original]).filter(Boolean), made = {}, times = places.length;
  const [meshes, tables] = [true, false].map(solid => things.map(geometryOf).filter(geometry => isMesh(geometry) === solid));
  const count = times * meshes.reduce((sum, mesh) => sum + (recipeOf(mesh)?.count ?? 1), 0);
  if (count > most) throw `This makes ${count.toLocaleString("en")} copies. At most ${most.toLocaleString("en")} work.`;
  for (const { length, points, links } of tables) {
    enough(times * (links ? points.length : length), links ? "points" : "dots");
    if (links) enough(times * links.length, "lines");
  }
  let hold;
  const anchor = () => hold ??= anchorOf(things, held);
  const copy = thing => {
    const { placement, rig, ...rest } = thing, geometry = (isMesh(geometryOf(thing)) ? meshCopies : tableCopies)(thing, places, anchor, made);
    return thing.geometry ? { ...rest, geometry } : geometry;
  };
  return Object.assign(made, { copies: Array.isArray(original) ? original.map(thing => thing && copy(thing)) : copy(original) });
}

const known = new WeakMap();
export function copied(original, elements, held) {
  const own = known.get(original) ?? known.set(original, new WeakMap()).get(original), last = own.get(elements);
  if (last?.held === held && !last.broken) return last;
  const list = withoutGaps(elements), frames = isFrames(list), flat = !!original.layers, crowded = crowd(list, flat ? mostDrawings : most);
  if (crowded) return { fault: crowded };
  const places = frames ? list : placesOf(list), fault = !frames && faultOf(places);
  if (fault) return { fault };
  const made = Object.assign((flat ? flatCopies : solidCopies)(original, places, held), { held });
  own.set(elements, made);
  return made;
}
