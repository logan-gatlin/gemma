import { array, input, number, output, struct, typeOf, union, vector, type Kind, type Numbers, type Sets, type Vector2, type Vector3 } from "@gemma/core";
import type { Channels } from "@gemma/core/blocks.ts";
import { keysOf, memo, node, plural, raw } from "@gemma/core/internal.ts";
import { handle } from "@gemma/graphics/board.ts";
import { isColumn, type Column } from "@gemma/graphics/pass.ts";
import { between, type End } from "@gemma/scene/between.ts";
import { copied, reachOf } from "@gemma/scene/copies.ts";
import { preview } from "@gemma/scene/copies-screen.ts";
import { middlesOf } from "@gemma/scene/dots.ts";
import { columnOf } from "@gemma/scene/internal.ts";
import { markerBy, spaceIn, spaceOf } from "@gemma/scene/marker.ts";
import { viewSetting } from "@gemma/scene/orbit.ts";
import { changed, isPlaced, isTable, likeThese, place, placesOf, placesShape, spots, kindsWithin, withoutGaps, type Places, type Settled } from "@gemma/scene/places.ts";
import { onlyAsDots, portrait, width } from "@gemma/scene/portrait.ts";
import { picked } from "@gemma/scene/posed.ts";
import { scope, shifted, width as across, type Point } from "@gemma/scene/scope.ts";
import { bars, barsOf, strip } from "@gemma/scene/strip.ts";
import { field, plate, readout } from "@gemma/ui";
import { passage, rangePanel } from "./range-panel.ts";
import { either, isSound, kindOf, mix, type Either } from "./sounds.ts";

type Progress = number | readonly (number | null)[];
type Value = Either | Vector2 | Vector3 | Places;
const ends = { toLow: "At 0", toHigh: "At 1" }, names = keysOf(ends), flat = vector(2), solid = vector(3), ghosts = 1000;
const one = union(either, flat, solid, placesShape) as Kind<Value>, many = union(number(), flat, solid, spots, array(union(flat, solid, struct(place, "place")))) as Kind<Value>;

const placed = () => names.some(name => isPlaced(typeOf(name)));
const lengths = () => names.map(name => kindsWithin(typeOf(name)).flatMap(({ type, length }) => type === "vector" && (length === 2 || length === 3) ? [length] : [])).filter(own => own.length);

function endOf(name: keyof typeof ends, value: number, description: string) {
  const label = ends[name], places = placed(), deep = lengths(), flatly = !places && deep.every(own => !own.includes(3));
  if (typeOf(name) || !places && !deep.length) return input(places ? many : one, value, description, { label });
  return input((flatly ? flat : solid) as Kind<Value>, flatly ? [0, 0] : [0, 0, 0], description, { label });
}
function resultOf(): Kind {
  if (placed()) return likeThese(typeOf("toHigh"), typeOf("toLow"));
  const deep = lengths();
  if (deep.length) return !deep.every(own => own.includes(2)) ? solid : deep.some(own => own.includes(3)) ? union(flat, solid) : flat;
  return ["progress", ...names].some(name => typeOf(name)) ? kindOf(names, ["progress"]) : union(either, flat, solid);
}

const isMany = (value: Value): value is Places => typeof value === "object" && (isTable(value) || typeof (value as readonly unknown[])[0] !== "number");
const lifted = (value: number | Numbers): Vector3 => typeof value === "number" ? [value, value, value] : [value[0], value[1], value[2] ?? 0];
const isDeep = (value: unknown) => Array.isArray(value) && value.length > 2;
const step = (from: number, to: number, share: number) => share === 0 ? from : share === 1 ? to : from + (to - from) * share;
function sure(result: number | Numbers) {
  if (typeof result === "number" ? !Number.isFinite(result) : !result.every(Number.isFinite)) throw "The result is too large";
  return { result: result as Value };
}

function course(points: readonly (Vector3 | null)[], at: Vector3 | null, deep: boolean) {
  const [low, high, now] = [...points, at].map((point): Point | null => point && (deep ? point : [point[0], point[1]]));
  return scope(deep, [low, high, now].filter(point => point !== null), [low, high].flat().some(n => n) ? 0.1 : 50, (p, on, unit) => {
    if (low && high) p.path([on(low), on(high)], { stroke: "#89bcb4", width: 1.6 });
    [low, high].forEach((point, i) => {
      const onDrag: Sets = { [names[i]]: by => shifted(point ?? [0, 0], by, unit, deep).slice(0, deep ? 3 : 2) };
      if (point) handle(p, on(point), { dot: "hand", onDrag });
    });
    if (now) p.circle(...on(now), 5, { fill: "#d83a26", lift: 1 });
  });
}

const faint = memo((places: Settled) => changed(places, { color: Float64Array.from({ length: 4 * places.length }, (_, i) => i % 4 === 3 ? 1 : 0.6), opacity: new Float64Array(places.length).fill(0.16) }));
function journey(made: Settled, rests: readonly End[], view: Vector2) {
  const tables = rests.map(end => isTable(end) ? end : placesOf([end])), { length } = made;
  if (onlyAsDots(made)) return portrait([made], view, { box: reachOf(tables) });
  const thing = markerBy(...tables.map(end => isColumn(columnOf(end, "position")) ? spaceIn(middlesOf(end), length) : spaceOf(end))), copies = (places: Settled) => copied(thing, places, "Origin").copies;
  const still = tables.map(table => copies(faint(table)));
  return portrait([...length > ghosts ? [] : still, copies(made)], view, { box: reachOf(still) });
}

export default node({
  whole: "each",
  name: "Linear Interpolate", accent: "#6cc9a7",
  description: "Go from one number, vector, set of places or sound to another as the progress goes from 0 to 1",
  tags: ["rescale", "range", "map", "fit", "linear", "convert", "scale", "fade", "reverse", "remap", "lerp", "interpolate", "linear interpolation",
    "between", "offset", "sound", "crossfade", "blend", "mix", "dry", "wet", "morph", "places", "points", "vector", "gather", "scatter", "fly", "swarm", "transition"],
  icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
    <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
  </svg>`,
  settings: { view: viewSetting },
  inputs: () => ({
    progress: input((placed() ? union(number(), array(number())) : number()) as Kind<Progress>, null, "Where to go between the two ends, from 0 to 1, or a number for each place."),
    toLow: endOf("toLow", 0, "What comes out when Progress is 0: a number, a vector, places or a sound."),
    toHigh: endOf("toHigh", 1, "What comes out when Progress is 1."),
  }),
  outputs: () => ({ result: output(resultOf() as Kind<Value>, "What lies between the two ends.") }),
  execute(given, { channels }: { readonly channels?: Channels }) {
    const { toLow, toHigh } = given, numeric = typeof toLow === "number" && typeof toHigh === "number";
    const column = (!numeric || typeof given.progress !== "number") && typeOf("progress")?.items && raw<Column>("progress")?.data, progress = isColumn(column) ? column : given.progress;
    if (progress === null || toLow === null || toHigh === null) return { result: null };
    if (numeric) return sure(step(toLow, toHigh, progress as number));
    if (isSound(toLow) || isSound(toHigh)) {
      const share = progress as number;
      return mix(channels, [[ends.toLow, toLow as Either, 1 - share, "toLow"], [ends.toHigh, toHigh as Either, share, "toHigh"]]);
    }
    if (isMany(toLow) || isMany(toHigh)) {
      const rests = [toLow, toHigh].map(value => isMany(value) ? placesOf(value) : lifted(value as number | Numbers)), result = between(rests[0], rests[1], progress, [ends.toLow, ends.toHigh, "Progress"]);
      return { result, strip: isColumn(progress) && (() => picked(progress, bars)), picture: ({ view }) => journey(result, rests, view) };
    }
    const share = progress as number;
    const [from, to] = [toLow, toHigh].map(value => lifted(value as number | Numbers)), long = [toLow, toHigh].some(isDeep) ? 3 : 2;
    return sure(from.slice(0, long).map((n, i) => step(n, to[i], share)));
  },
  display({ progress, ...given }, { result, error, strip: some, picture }) {
    const { toLow, toHigh } = given, places = placed();
    if (!places && !lengths().length) return rangePanel(["progress", progress], ["toLow", toLow], ["toHigh", toHigh], ["result", result, error], result == null ? null : progress as number);
    const [low, high] = names.map(name => {
      const value = given[name], told = value && isMany(value) ? plural(withoutGaps(value).length, "place") : value;
      return (typeOf(name) ? readout(told, { color: "cable" }).width(places ? width : across) : field(name, { step: 1 })).ports({ input: name });
    });
    if (!places) {
      const [from, to, at] = [toLow, toHigh, result].map(value => value == null ? null : lifted(value as number | Numbers));
      return plate(passage(["progress", progress], ["result", result, error], across), low, course([from, to], at, [toLow, toHigh].some(isDeep)), high);
    }
    const shares = Array.isArray(some) ? some as Numbers : some ? [] : progress;
    return plate(
      (typeof shares === "object" && shares ? strip(width, barsOf(shares)) : readout(shares).width(width)).ports({ input: "progress" }),
      low, preview(picture, false, error).ports({ output: "result" }), high,
    );
  },
});
