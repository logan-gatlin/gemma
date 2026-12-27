import { union, type Bounds, type Kind, type Mesh, type Table, type Transform, type Vector3 } from "@gemma/core";
import { atMost, memo } from "@gemma/core/internal.ts";
import { bounds, drawing } from "@gemma/graphics";
import { about, lateMesh } from "@gemma/graphics/pass.ts";
import { copiedDots, dotsOf, enough } from "./dots.ts";
import { copiedLines, linesOf } from "./lines.ts";
import { isMesh, numbersOf } from "./moved.ts";
import { drawnAt, isFrames, placesOf, usable, withoutGaps, type Frames, type Listed, type Places, type Settled } from "./places.ts";
import { isOnCard, joined, LaidHere, placement, Recipe, recipeFor, type Seats } from "./laid.ts";
import { row } from "./on-card.ts";
import { home } from "./orbit.ts";
import { portrait } from "./portrait.ts";
import { added, merged, recipes, transformAt, withCopies } from "./recipe.ts";
import { around, meshBox } from "./surface.ts";
import type { Drawing, Layer } from "@gemma/graphics/drawing.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { objects, type Lines, type Material } from "./shapes.ts";

export { isMesh };
export type Geometry = Mesh | Listed | Lines;
interface Placed { readonly geometry: Geometry; readonly placement: Transform; readonly material?: Material }
export type Solid = Geometry | Placed;
type Original = Drawing | Solid | readonly (Solid | null)[];
interface Making { broken?: boolean; extent?: Bounds | null }
interface Copied<T> extends Making { readonly copies: T; readonly held: string }
const most = 1_000_000, mostDrawings = 10_000;

const placed = memo((geometry: Geometry) => objects.from({ geometry }));
const isObject = (thing: Solid): thing is Placed => "geometry" in thing && !about(thing);
export const geometryOf = (thing: Solid): Geometry => isObject(thing) ? thing.geometry : thing;
export const placedOf = (thing: Solid): Placed => isObject(thing) ? thing : placed(thing);

export function copiesOf<T>(shape: Kind<T>): Kind<T> {
  if (shape.union) return union(...shape.union.map(copiesOf)) as Kind<T>;
  return shape.mesh ? withCopies(shape.mesh) as Kind<T> : shape.items || shape.fields?.geometry || shape.fields?.links ? shape : drawing() as Kind<T>;
}

export const recipeOf = (mesh: object) => recipes.get(mesh);

const flatBox = memo((drawing: Drawing): Bounds | null => {
  const box = bounds(drawing);
  return box && [[box[0], box[2]], [box[1], box[3]], [0, 0]];
});
const spanned = memo(({ base, laid }: Recipe<Drawing | Geometry>) => laid.span(boxOf(base)));
const snug = memo(({ base, laid }: Recipe<Mesh>) => laid.span(boxOf(base), laid.onCard ? undefined : numbersOf(base, "position")));
export function boxOf(original: Drawing | Geometry): Bounds | null {
  if (!isMesh(original)) return "layers" in original ? flatBox(original) : "links" in original ? linesOf(original).box : dotsOf(original).box;
  const recipe = recipeOf(original);
  return recipe ? spanned(recipe) : about(original).vertices ? meshBox(original) : null;
}

function boxAt(thing: Solid, tight: boolean) {
  const { geometry, placement: place } = placedOf(thing), recipe = recipeOf(geometry);
  if (!place) return tight && recipe ? snug(recipe) : boxOf(geometry);
  const base = recipe?.base ?? geometry, own = placement(place), all = recipe ? joined(own, recipe.laid) : own;
  return all.span(boxOf(base), tight && !all.onCard && isMesh(base) && about(base).vertices ? numbersOf(base, "position") : undefined);
}
export const reachOf = (things: readonly Solid[], tight = false) => around(things.map(thing => boxAt(thing, tight)));

export const holds = ["Origin", "Middle", "Base"] as const;
function anchorOf(held: string, reach: () => Bounds | null): Vector3 {
  const box = held === "Origin" ? null : reach();
  if (!box) return [0, 0, 0];
  return three(k => held === "Base" && k === 1 ? box[k][0] : (box[k][0] + box[k][1]) / 2);
}

function flatCopies(original: Drawing, places: Seats, held: string) {
  const recipe = recipeFor(original, null, places, () => anchorOf(held, () => flatBox(original))), { rows } = recipe.laid, layers: Layer[] = [];
  for (let at = 0; at < rows.length; at += row)
    layers.push(...drawnAt(original, transformAt(rows, at), rows.slice(at + 16, at + row), rows[at + 3]));
  return { copies: { layers }, extent: spanned(recipe) };
}

function meshFrom(attributes: Table<Kind>, recipe: Recipe<Mesh>, made: Making = {}) {
  const copies = lateMesh({ ...attributes, ...added }, () => {
    made.broken = true;
    const columns = merged(recipe);
    made.broken = false;
    return columns;
  }, about(recipe.base).vertices * recipe.count, {
    outlives: () => recipe.held,
    preview: mesh => portrait([mesh], home, { width: 220, height: 150, rim: 6 })?.picture ?? null,
  });
  recipes.set(copies, recipe);
  return copies;
}
export const copiesAt = (copies: Mesh, { base, each, count, places }: Recipe<Mesh>, rows: Float64Array) =>
  meshFrom(about(copies).mesh, new Recipe(base, each, count, () => new LaidHere(rows), places));

function tableCopies(table: Listed | Lines, places: Seats, anchor: () => Vector3, place: Transform | undefined) {
  const { laid, count } = recipeFor(table, null, places, anchor, place);
  return "links" in table ? copiedLines(table, laid, count) : copiedDots(table, laid, count);
}

function solidCopies(original: Solid | readonly (Solid | null)[], places: Seats, held: string) {
  const list = Array.isArray(original) as boolean ? original as readonly (Solid | null)[] : [original as Solid], things = list.filter(thing => thing !== null), made: Making = {}, times = places.length;
  const geometries = things.map(geometryOf), meshes = geometries.filter(isMesh), tables = geometries.filter((geometry): geometry is Listed | Lines => !isMesh(geometry));
  const count = times * meshes.reduce((sum, mesh) => sum + (recipeOf(mesh)?.count ?? 1), 0);
  atMost(count, most, "copies");
  for (const table of tables) {
    const lines = "links" in table;
    enough(times * (lines ? table.points.length : table.length), lines ? "points" : "dots");
    if (lines) enough(times * table.links.length, "lines");
  }
  let hold: Vector3 | undefined;
  const anchor = () => hold ??= anchorOf(held, () => reachOf(things, true));
  const copy = (thing: Solid) => {
    const { geometry: own, placement: place } = placedOf(thing);
    const geometry = isMesh(own) ? meshFrom(about(own).mesh, recipeFor(own, recipeOf(own), places, anchor, place), made) : tableCopies(own, places, anchor, place);
    if (!isObject(thing)) return geometry;
    const { placement, rig, ...rest } = thing as typeof thing & { readonly rig?: unknown };
    return objects.from({ ...rest, geometry });
  }, copies = list.map(thing => thing && copy(thing));
  return Object.assign(made, { copies: Array.isArray(original) ? copies : copies[0] });
}

const seated = (table: Listed) => usable(isOnCard(table) ? table : placesOf(table));
const known = new WeakMap<object, WeakMap<object, Copied<Original>>>();
export function copied<T extends Original>(original: T, elements: Places | Frames, held: string): Copied<T> {
  let own = known.get(original);
  if (!own) known.set(original, own = new WeakMap());
  const last = own.get(elements);
  if (last?.held === held && !last.broken) return last as Copied<T>;
  const flat = "layers" in original;
  atMost(elements.length, flat ? mostDrawings : most, flat ? "copies of a drawing" : "copies");
  const places = isFrames(elements) ? elements.filter(frame => frame !== null) : seated(withoutGaps(elements)) as Settled;
  const made = Object.assign(flat ? flatCopies(original, places, held) : solidCopies(original, places, held), { held }) as Copied<T>;
  own.set(elements, made);
  return made;
}
