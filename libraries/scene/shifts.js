import { transforms } from "@gemma/core";
import { columnOf, draw } from "@gemma/graphics/pass.js";
import { geometryOf, isMesh, recipeOf } from "./copies.js";
import { dotsOf } from "./dots.js";
import { placement } from "./laid.js";
import { originOf } from "./moved.js";
import { namesOf, paired } from "./names.js";
import { matrixOf, stageOf } from "./painting.js";
import { seenIn } from "./seen.js";
import { drawn, none, sceneView } from "./shadows.js";
import { standard } from "./shapes.js";
import { arrange } from "./things.js";
import { shifting } from "./wgsl.js";

const still = transforms.identity(3), solid = transform => transforms.solid(transform ?? still), unknown = Array(20).fill(0), alone = placement(still);

function numbered(places, old) {
  if (places.length !== old.length) return null;
  const levels = places.map((table, i) => paired(namesOf(table), namesOf(old[i])).from);
  return levels.reduce((all, from, level) => {
    const next = new Float32Array(all.length * from.length), { length } = old[level];
    all.forEach((outer, o) => from.forEach((inner, i) => { next[o * from.length + i] = outer < 0 || inner < 0 ? -1 : outer * length + inner; }));
    return next;
  }, Float32Array.of(0));
}

function pastOf(geometry, old) {
  if (geometry.links || !old || old.links || isMesh(geometry) !== isMesh(old)) return null;
  if (!isMesh(geometry)) return { wires: [dotsOf(old).columns.position, paired(namesOf(geometry), namesOf(old)).from] };
  const [now, last] = [geometry, old].map(recipeOf), [base, was] = [now?.base ?? geometry, last?.base ?? old];
  if (base !== was && (base.vertices !== was.vertices || originOf(base) !== originOf(was))) return null;
  const from = numbered(now?.places ?? [], last?.places ?? []);
  return from?.length === (now?.count ?? 1) ? { normal: columnOf(was, "position"), wires: [(last?.laid ?? alone).drawn.spots, from] } : null;
}

export function shiftsOf(camera, size, things, old) {
  const pasts = new Map(), moving = [], models = things.flatMap((thing, i) => {
    const [geometry, was] = [thing, old[i]].map(item => item && geometryOf(item)), inverse = geometry && was && transforms.inverse(solid(thing.placement));
    if (!inverse) return unknown;
    if (geometry !== was) {
      if (!pasts.has(geometry)) pasts.set(geometry, { was, past: pastOf(geometry, was) });
      const known = pasts.get(geometry);
      if (known.was !== was || !known.past) return unknown;
      moving[i] = thing;
    }
    return [...transforms.matrix(transforms.join(solid(old[i].placement), inverse)), Number(geometry !== was), 0, 0, 0];
  });
  return { models: models.length ? models : unknown, shifts: moving.length ? shiftMap(camera, size, moving, old, pasts) : null };
}

function shiftMap(camera, { width, height }, moving, old, pasts) {
  const things = Array.from(moving, thing => thing ?? null), scene = arrange(things, old, standard, camera, () => 1), clear = [0];
  if (!scene.parts.length) return null;
  const views = [{ values: sceneView(matrixOf(camera, scene), camera, 0, { width, height }) }], seen = seenIn(scene, views);
  return draw({
    width, height, targets: { shifts: "rgba16f" }, codes: [shifting], tables: [scene.things, none, none], sheet: null, samples: 1, clear,
    images: scene.parts.map(({ art }) => art), views, picks: seen.picks,
    parts: scene.parts.map((part, i) => {
      const { normal = null, wires } = pasts.get(geometryOf(things[part.items[0]])).past;
      return { ...drawn(seen, part), levels: undefined, columns: Object.values({ ...(part.soup ?? part).columns, normal }), wires, code: 0, images: [i], solid: stageOf(part, "gemmaShift") };
    }),
  }).shifts;
}
