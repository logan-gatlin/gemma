import type { Vector3 } from "@gemma/core";
import type { Spot } from "./tracked-find.ts";
import type { Look } from "./tracked-look.ts";

const { abs, hypot, max, min, PI } = Math;
const calm = 0.05, lively = 80, change = 1;
const hold = 0.2, memory = 1, often = 0.1, seldom = 0.3, polish = 2, sure = 0.5;

interface Found { readonly sure: number; readonly right: number; readonly places: readonly Vector3[] }
interface Kept extends Found { readonly box: Spot; readonly speeds: readonly Vector3[]; readonly seen: number; readonly there: boolean }
export interface State { readonly sought: number | null; readonly open: boolean; readonly all: readonly (Kept | null)[] }
interface Moment { readonly view: Look; readonly fresh: boolean; readonly now: number; readonly most: number; readonly thorough: boolean }
export interface Steps {
  search(view: Look): readonly Spot[]; study(view: Look, box: Spot): Found; next(places: readonly Vector3[]): Spot; mend(found: Pick<Found, "right">, old: Pick<Found, "right">): Partial<Pick<Found, "right">>;
}

export const nothing: State = Object.freeze({ sought: null, open: false, all: [] });
const each = (place: Vector3, value: (n: number, axis: 0 | 1 | 2) => number): Vector3 => [value(place[0], 0), value(place[1], 1), value(place[2], 2)];

const share = (cutoff: number, seconds: number) => 1 / (1 + 1 / (2 * PI * cutoff * seconds));

function steadied(places: readonly Vector3[], old: Kept | null, size: number, seconds: number) {
  if (!old || !(seconds > 0)) return { places, speeds: places.map((): Vector3 => [0, 0, 0]) };
  const turning = share(change, seconds), speeds = places.map((place, i) => each(place, (n, axis) => {
    const speed = old.speeds[i][axis];
    return speed + turning * ((n - old.places[i][axis]) / (size * seconds) - speed);
  }));
  return { speeds, places: places.map((place, i) => each(place, (n, axis) => {
    const from = old.places[i][axis];
    return from + share(calm + lively * abs(speeds[i][axis]), seconds) * (n - from);
  })) };
}

const apart = (a: readonly Vector3[], b: readonly Vector3[]) => a.reduce((sum, [x, y], i) => sum + hypot(x - b[i][0], y - b[i][1]), 0) / a.length;

export function follow({ sought, open: waiting, all: known }: State, { view, fresh, now, most, thorough }: Moment, { search, study, next, mend }: Steps): State {
  const all = known.slice(0, most).map(one => one && !one.there && now - one.seen > memory ? null : one), there = () => all.filter(one => one !== null && one.there);
  const twins = (found: Found & { readonly box: Spot }, others: typeof all) => others.some(one => one?.there && apart(found.places, one.places) < found.box.size / 8);

  function step(box: Spot) {
    const found = study(view, box);
    return found.sure < sure ? null : { ...found, box: next(found.places) };
  }

  function keep(i: number, { places, ...found }: NonNullable<ReturnType<typeof step>>, old: Kept | null) {
    const last = all[i];
    all[i] = { ...found, ...last && mend(found, last), ...steadied(places, old, found.box.size, old ? now - old.seen : 0), seen: now, there: true };
  }

  if (fresh) all.forEach((one, i) => {
    if (!one?.there) return;
    const found = step(one.box);
    if (found && twins(found, all.slice(0, i))) all[i] = null;
    else if (found) keep(i, found, one);
    else all[i] = { ...one, there: false };
  });
  const lost = all.some(one => one && !one.there), wait = thorough || lost ? 0 : there().length ? seldom : often;
  const open = (fresh || waiting) && there().length < most;
  if (!open || sought !== null && now - sought < wait) return { sought, open, all };

  for (const start of search(view)) {
    if (there().length === most) break;
    if (all.some(one => one?.there && hypot(one.box.x - start.x, one.box.y - start.y) < max(one.box.size, start.size) / 4)) continue;
    let found = step(start);
    for (let i = 0; found && i < polish; i++) found = step(found.box);
    if (!found || twins(found, all)) continue;
    const far = all.map(one => one && !one.there ? apart(found.places, one.places) / found.box.size : Infinity), near = far.indexOf(min(...far));
    const free = Array.from({ length: most }, (_, i) => i).find(i => !all[i]), place = far[near] < 1 ? near : free ?? near;
    while (all.length < place) all.push(null);
    keep(place, found, far[place] < 0.5 ? all[place] : null);
  }
  return { sought: now, open: false, all };
}

export function visible({ all }: Pick<State, "all">, now: number) {
  const seen = all.map(one => one && (one.there || now - one.seen <= hold) ? one : null);
  return seen.slice(0, 1 + seen.findLastIndex(Boolean));
}
