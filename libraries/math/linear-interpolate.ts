import { all, warn, type Handler, type Numbers, type Points, type Vector2, type Vector3 } from "@gemma/core";
import type { Channels } from "@gemma/core/blocks.ts";
import { keysOf, memo, mustMatch, nodeError, plugged, plural, toward, typeOf } from "@gemma/core/internal.ts";
import { handle } from "@gemma/graphics/board.ts";
import { isColumn } from "@gemma/graphics/pass.ts";
import { between, type End } from "@gemma/scene/between.ts";
import { copied, reachOf } from "@gemma/scene/copies.ts";
import { preview } from "@gemma/scene/copies-screen.ts";
import { middlesOf } from "@gemma/scene/dots.ts";
import { columnOf } from "@gemma/scene/internal.ts";
import { markerBy, spaceIn, spaceOf } from "@gemma/scene/marker.ts";
import { home } from "@gemma/scene/orbit.ts";
import { changed, isTable, placesOf, withoutGaps, type Place, type Settled } from "@gemma/scene/places.ts";
import { onlyAsDots, portrait, width } from "@gemma/scene/portrait.ts";
import { scope, shifted, width as across, type Point } from "@gemma/scene/scope.ts";
import { barsOf, strip } from "@gemma/scene/strip.ts";
import { field, plate, readout } from "@gemma/ui";
import { passage, rangePanel } from "./range-panel.ts";
import { isSound, mix, type Either } from "./sounds.ts";

type Progress = number | readonly (number | null)[];
type Cloud = Points<Place> | readonly (Point | Place | null)[];
type Vectors<V = Point> = readonly (V | null)[];
type Value = Either | Point | Cloud;
type Blended<T> = T extends Vectors<Vector2> ? Vector2 : T extends Vectors<Vector3> ? Vector3 : T extends Cloud ? Settled : T;
const ends = { toLow: "At 0", toHigh: "At 1" }, names = keysOf(ends), ghosts = 1000;
const isMany = (value: Value | null): value is Cloud => value !== null && typeof value === "object" && !isSound(value) && (!Array.isArray(value) || typeof value[0] !== "number");
const lifted = (value: number | Numbers): Vector3 => typeof value === "number" ? [value, value, value] : [value[0], value[1], value[2] ?? 0];
const isDeep = (value: unknown) => Array.isArray(value) && value.length > 2;

function course(points: readonly (Vector3 | null)[], at: Vector3 | null, deep: boolean) {
  const [low, high, now] = [...points, at].map((point): Point | null => point && (deep ? point : [point[0], point[1]]));
  return scope(deep, [low, high, now].filter(point => point !== null), [low, high].flat().some(n => n) ? 0.1 : 50, (p, on, unit) => {
    if (low && high) p.path([on(low), on(high)], { stroke: "#89bcb4", width: 1.6 });
    [low, high].forEach((point, i) => {
      const onDrag: Handler = by => ({ [names[i]]: shifted(point ?? [0, 0], by, unit, deep).slice(0, deep ? 3 : 2) });
      if (point) handle(p, on(point), { port: names[i], dot: "hand", onDrag });
    });
    if (now) p.circle(...on(now), 5, { fill: "#d83a26", lift: 1 });
  });
}

const end = (value: Value): End => isMany(value) ? placesOf(value) : lifted(value as number | Numbers);
const faint = memo((places: Settled) => changed(places, { color: Float64Array.from({ length: 4 * places.length }, (_, i) => i % 4 === 3 ? 1 : 0.6), opacity: new Float64Array(places.length).fill(0.16) }));
function journey(made: Settled, rests: readonly End[], view: Vector2) {
  const tables = rests.map(end => isTable(end) ? end : placesOf([end])), { length } = made;
  if (onlyAsDots(made)) return portrait([made], view, { box: reachOf(tables) });
  const thing = markerBy(...tables.map(end => isColumn(columnOf(end, "position")) ? spaceIn(middlesOf(end), length) : spaceOf(end))), copies = (places: Settled) => copied(thing, places, "Origin").copies;
  const still = tables.map(table => copies(faint(table)));
  return portrait([...length > ghosts ? [] : still, copies(made)], view, { box: reachOf(still) });
}

type Row<T = Value> = {
  /** Wire a number from 0 to 1, or one per place. */
  progress: Progress | null;
  /** What comes out when Progress is 0: a number, a vector, places or a sound. @label At 0 */
  toLow: T | null;
  /** What comes out when Progress is 1. @label At 1 */
  toHigh: T | null;
};

type Result<T> = {
  /** What lies between the two ends. */
  result: Blended<T> | null;
};

const firstOf = memo((list: readonly unknown[]) => list.find(item => item !== null));

function vectors(value: Row["toLow"], name: keyof typeof ends): Vectors | undefined {
  if (!isMany(value) || !Array.isArray(value)) return;
  const first = firstOf(value);
  if (first ? Array.isArray(first) : typeOf(name)?.items?.type === "vector") return value;
}

function paired(given: readonly Row[], selected?: number): readonly Row[] {
  return given.flatMap((row, i) => {
    const { progress, toLow, toHigh } = row;
    const low = vectors(toLow, "toLow"), high = vectors(toHigh, "toHigh");
    const shares = progress !== null && typeof progress !== "number" ? progress : undefined;
    if (isMany(toLow) && !low || isMany(toHigh) && !high) return shares?.length === 1 ? { ...row, progress: shares[0] } : row;
    if (!low && !high && !shares) return row;
    const at = (n: number): Row => ({
      progress: shares ? shares[shares.length === 1 ? 0 : n] ?? null : progress,
      toLow: low ? low[low.length === 1 ? 0 : n] ?? null : toLow,
      toHigh: high ? high[high.length === 1 ? 0 : n] ?? null : toHigh,
    });
    if (selected !== undefined) return at(selected);
    let count = 1, first = "";
    for (const [name, list] of [["Progress", shares], [ends.toLow, low], [ends.toHigh, high]] as const) {
      if (!list || list.length === 1) continue;
      if (first) mustMatch([first, name], { length: count }, list);
      else { first = name; count = list.length; }
    }
    if (given.length === 1) return Array.from({ length: count }, (_, index) => at(index));
    if (first && count !== given.length) {
      const key = given.some(row => row.toLow !== toLow) ? ends.toLow : ends.toHigh;
      mustMatch([first, key], { length: count }, given);
    }
    return at(i);
  });
}

function local(row: Row): Row {
  const { toLow, toHigh } = row;
  const zero = (other: Value): Point => isMany(other) || isDeep(other) ? [0, 0, 0] : [0, 0];
  if (toLow === 0 && typeof toHigh === "object" && toHigh && !isSound(toHigh) && !plugged("toLow")) return { ...row, toLow: zero(toHigh) };
  if (toHigh === 1 && typeof toLow === "object" && toLow && !isSound(toLow) && !plugged("toHigh")) return { ...row, toHigh: zero(toLow) };
  return row;
}

export default class LinearInterpolate<T extends Value> {
  static meta = {
    name: "Linear Interpolate", accent: "#6cc9a7",
    description: "Go from one number, vector, set of places or sound to another as the progress goes from 0 to 1",
    tags: ["rescale", "range", "map", "fit", "linear", "convert", "scale", "fade", "reverse", "remap", "lerp", "interpolate", "linear interpolation",
      "between", "offset", "sound", "crossfade", "blend", "mix", "dry", "wet", "morph", "places", "points", "vector", "gather", "scatter", "fly", "swarm", "transition"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
    </svg>`,
  };
  view = home;
  toLow: number | Point = 0;
  toHigh: number | Point = 1;
  private channels?: (Channels | undefined)[];

  execute(given: readonly Row<T>[]): Result<T>[] {
    let channels: LinearInterpolate<T>["channels"];
    const results = paired(given).map((row, i): Result<Value> => {
      const { progress, toLow, toHigh } = local(row);
      if (progress === null || toLow === null || toHigh === null) return { result: null };
      if (isSound(toLow) || isSound(toHigh)) {
        if (!isSound(toLow) && toLow !== 0) {
          warn("At 0 must be a sound");
          return { result: null };
        }
        if (!isSound(toHigh) && toHigh !== 0) {
          warn("At 1 must be a sound");
          return { result: null };
        }
        if (typeof progress !== "number") return { result: null };
        const mixed = mix(this.channels?.[i], [[ends.toLow, toLow, 1 - progress, "toLow"], [ends.toHigh, toHigh, progress, "toHigh"]]);
        (channels ??= [])[i] = mixed.channels;
        if (mixed.error) warn(mixed.error);
        return { result: mixed.result };
      }
      if (isMany(toLow) || isMany(toHigh)) return { result: between(end(toLow), end(toHigh), progress, [ends.toLow, ends.toHigh, "Progress"]) };
      if (typeof progress !== "number") return { result: null };
      if (typeof toLow === "number" && typeof toHigh === "number") return { result: toward(toLow, toHigh, progress) };
      const from = lifted(toLow), to = lifted(toHigh);
      const at = (k: number) => toward(from[k], to[k], progress);
      return { result: isDeep(toLow) || isDeep(toHigh) ? [at(0), at(1), at(2)] : [at(0), at(1)] };
    });
    this.channels = channels;
    return results as Result<T>[];
  }

  display(row: Row) {
    const { outputs, index } = all<LinearInterpolate<T>>(), result = outputs[index]?.result;
    const { progress, ...given } = local(paired([row], index)[0]), error = nodeError();
    const { toLow, toHigh } = given, places = isMany(toLow) || isMany(toHigh);
    const share = typeof progress === "number" ? progress : null;
    if (!places && !Array.isArray(toLow) && !Array.isArray(toHigh)) return rangePanel(["progress", share], ["toLow", toLow], ["toHigh", toHigh], ["result", result, error], result == null ? null : share);
    const [low, high] = names.map(name => {
      const value = given[name], told = value && isMany(value) ? plural(withoutGaps(value).length, "place") : value;
      return (plugged(name) ? readout(told, { color: "cable" }).width(places ? width : across) : field(name, { step: 1 })).ports({ input: name });
    });
    if (!places) {
      const [from, to, at] = [toLow, toHigh, result].map(value => value == null || isSound(value) ? null : lifted(value as number | Numbers));
      return plate(passage(["progress", share], ["result", result, error], across), low, course([from, to], at, [toLow, toHigh].some(isDeep)), high);
    }
    const picture = result && typeof result === "object" && isTable(result) && toLow !== null && toHigh !== null
      ? journey(result, [end(toLow), end(toHigh)], this.view) : null;
    return plate(
      (progress && typeof progress === "object" ? strip(width, barsOf(progress)) : readout(progress).width(width)).ports({ input: "progress" }),
      low, preview(this, picture).ports({ output: "result" }), high,
    );
  }
}
