import { transforms, type Size, type Transform } from "@gemma/core";
import { spaces } from "@gemma/core/internal.ts";
import { about, draw, type Data } from "@gemma/graphics/pass.ts";
import { columnOf } from "./internal.ts";
import { geometryOf, isMesh, placedOf, recipeOf, type Geometry, type Solid } from "./copies.ts";
import { dotsOf } from "./dots.ts";
import { placement, type Seats } from "./laid.ts";
import { originOf } from "./moved.ts";
import { namesOf, paired } from "./names.ts";
import { matrixOf, stageOf } from "./painting.ts";
import { seenIn } from "./seen.ts";
import { drawn, none, sceneView } from "./shadows.ts";
import { standard } from "./shapes.ts";
import { arrange, type Objects } from "./things.ts";
import { shifting } from "./wgsl.ts";
import type { View } from "./view.ts";

interface Past { readonly normal?: Data; readonly wires: readonly Data[] }
type Pasts = Map<Geometry, { readonly was: Geometry; readonly past: Past | null }>;
const still = spaces.identity(3), solid = (transform: Transform | undefined) => spaces.solid(transform ?? still), unknown = Array<number>(20).fill(0), alone = placement(still);

function numbered(places: readonly Seats[], old: readonly Seats[]) {
  if (places.length !== old.length) return null;
  const levels = places.map((table, i) => paired(namesOf(table), namesOf(old[i])).from);
  return levels.reduce((all, from, level) => {
    const next = new Float32Array(all.length * from.length), { length } = old[level];
    all.forEach((outer, o) => from.forEach((inner, i) => { next[o * from.length + i] = outer < 0 || inner < 0 ? -1 : outer * length + inner; }));
    return next;
  }, Float32Array.of(0));
}

function pastOf(geometry: Geometry, old: Geometry): Past | null {
  if ("links" in geometry || "links" in old) return null;
  if (!isMesh(geometry)) return isMesh(old) ? null : { wires: [dotsOf(old).columns.position, paired(namesOf(geometry), namesOf(old)).from] };
  if (!isMesh(old)) return null;
  const [now, last] = [geometry, old].map(recipeOf), [base, was] = [now?.base ?? geometry, last?.base ?? old];
  if (base !== was && (about(base).vertices !== about(was).vertices || originOf(base) !== originOf(was))) return null;
  const from = numbered(now?.places ?? [], last?.places ?? []);
  return from?.length === (now?.count ?? 1) ? { normal: columnOf(was, "position"), wires: [(last?.laid ?? alone).drawn.spots, from] } : null;
}

export function shiftsOf(camera: View, size: Size, things: Objects, old: Objects) {
  const pasts: Pasts = new Map(), moving: Solid[] = [], models = things.flatMap((thing, i) => {
    const last = old[i];
    if (!thing || !last) return unknown;
    const { geometry, placement } = placedOf(thing), { geometry: was, placement: before } = placedOf(last), inverse = transforms.inverse(solid(placement));
    if (!inverse) return unknown;
    if (geometry !== was) {
      let known = pasts.get(geometry);
      if (!known) pasts.set(geometry, known = { was, past: pastOf(geometry, was) });
      if (known.was !== was || !known.past) return unknown;
      moving[i] = thing;
    }
    return [...spaces.matrix(transforms.join(solid(before), inverse)), Number(geometry !== was), 0, 0, 0];
  });
  return { models: models.length ? models : unknown, shifts: moving.length ? shiftMap(camera, size, moving, old, pasts) : null };
}

function shiftMap(camera: View, { width, height }: Size, moving: Objects, old: Objects, pasts: Pasts) {
  const things = Array.from<Solid | null | undefined, Solid | null>(moving, thing => thing ?? null), scene = arrange(things, old, standard, camera, () => 1), clear = [0];
  if (!scene.parts.length) return null;
  const views = [{ values: sceneView(matrixOf(camera, scene), camera, 0, { width, height }) }], seen = seenIn(scene, views);
  return draw({
    width, height, targets: { shifts: "rgba16f" }, codes: [shifting], tables: [scene.things, none, none], sheet: null, samples: 1, clear,
    images: scene.parts.map(({ art }) => art), views, picks: seen.picks,
    parts: scene.parts.map((part, i) => {
      const thing = things[part.items[0]], { normal = null, wires = null } = thing && pasts.get(geometryOf(thing))?.past || {};
      return { ...drawn(seen, part), levels: undefined, columns: Object.values({ ...(part.soup ?? part).columns, normal }), wires, code: 0, images: [i], solid: stageOf(part, "gemmaShift") };
    }),
  }).shifts;
}
