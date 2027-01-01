import type { Color, Handler, Kind, Sound, Vector2, Vector3, Vector4 } from "@gemma/core";
import type { Channels } from "@gemma/core/blocks.ts";
import { clamp, keysOf, nodeError, plugged, toward, typeOf } from "@gemma/core/internal.ts";
import { handle } from "@gemma/graphics/board.ts";
import { scope, shifted, width, type Point } from "@gemma/scene/scope.ts";
import { field, plate, readout } from "@gemma/ui";
import { passage, scalePanel } from "./scale-panel.ts";
import { isSound, mix } from "./sounds.ts";

type End = number | Point | Vector4;
type Value = End | Color | Sound;
type Blended<A, B> = A extends Sound ? Sound : B extends Sound ? Sound
  : A extends Color ? Color : B extends Color ? Color
  : A extends Vector4 ? Vector4 : B extends Vector4 ? Vector4
  : A extends Vector3 ? Vector3 : B extends Vector3 ? Vector3
  : A extends Vector2 ? Vector2 : B extends Vector2 ? Vector2 : number;
const ends = { toLow: "At 0", toHigh: "At 1" }, names = keysOf(ends);
const size = (value?: Value) => Array.isArray(value) ? value.length : 0;
const part = (value: End, k: number) => typeof value === "number" ? value : value[k] ?? 0;

function blend(low: End, high: End, progress: number): End {
  if (typeof low === "number" && typeof high === "number") return toward(low, high, progress);
  const dimensions = Math.max(size(low), size(high));
  const color = dimensions === 4 && names.some(name => typeOf<Kind>(name)?.name === "color");
  const at = (i: number) => {
    const n = toward(part(low, i), part(high, i), progress);
    return color ? clamp(n) : n;
  };
  if (dimensions === 4) return [at(0), at(1), at(2), at(3)];
  return dimensions === 3 ? [at(0), at(1), at(2)] : [at(0), at(1)];
}

function course(values: readonly (Value | undefined)[]) {
  const deep = values.some(v => size(v) === 3);
  const [low, high, now] = values.map((v): Point | null => v === undefined || isSound(v) ? null
    : deep ? [part(v, 0), part(v, 1), part(v, 2)] : [part(v, 0), part(v, 1)]);
  return scope(deep, [low, high, now].filter(point => point !== null), [low, high].flat().some(n => n) ? 0.1 : 50, (p, on, unit) => {
    if (low && high) p.path([on(low), on(high)], { stroke: "#89bcb4", width: 1.6 });
    [low, high].forEach((point, i) => {
      const onDrag: Handler = by => ({ [names[i]]: shifted(point ?? [0, 0], by, unit, deep).slice(0, deep ? 3 : 2) });
      if (point) handle(p, on(point), { port: names[i], dot: "hand", onDrag });
    });
    if (now) p.circle(...on(now), 5, { fill: "#d83a26", lift: 1 });
  });
}

type Row<A = Value, B = Value> = {
  /** Wire a number from 0 to 1. */
  progress: number;
  /** What comes out when Progress is 0: a number, vector, color or sound. @label At 0 */
  toLow: A;
  /** What comes out when Progress is 1. @label At 1 */
  toHigh: B;
};

type Result<A, B> = {
  /** What lies between the two ends. */
  result: Blended<A, B>;
};

function local(row: Row): Pick<Row, "toLow" | "toHigh">;
function local(row: Partial<Row>): Partial<Row>;
function local({ toLow, toHigh }: Partial<Row>): Partial<Row> {
  const zero = (n: number): End => n === 4 ? [0, 0, 0, 0] : n === 3 ? [0, 0, 0] : [0, 0];
  if (toLow === 0 && size(toHigh) && !plugged("toLow")) toLow = zero(size(toHigh));
  if (toHigh === 1 && size(toLow) && !plugged("toHigh")) toHigh = zero(size(toLow));
  return { toLow, toHigh };
}

export default class LinearInterpolate<A extends Value = number, B extends Value = number> {
  static meta = {
    name: "Linear Interpolate", accent: "#6cc9a7",
    description: "Go from one number, vector, color or sound to another as the progress goes from 0 to 1",
    tags: ["rescale", "range", "map", "fit", "linear", "convert", "scale", "fade", "reverse", "remap", "lerp", "interpolate", "linear interpolation",
      "between", "offset", "sound", "crossfade", "blend", "mix", "dry", "wet", "color", "points", "vector", "transition"],
    icon: `<svg viewBox="0 0 18 18" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">
      <path d="M5.5 3.5h7M2.5 14.5h13M5.5 3.5L2.5 14.5M12.5 3.5l3 11"/>
    </svg>`,
  };
  toLow: End = 0;
  toHigh: End = 1;
  private channels?: Channels;

  execute(row: Row<A, B>): Result<A, B> {
    const { progress } = row, { toLow, toHigh } = local(row);
    if (isSound(toLow) || isSound(toHigh)) {
      if (!isSound(toLow) && toLow !== 0) throw "At 0 must be a sound";
      if (!isSound(toHigh) && toHigh !== 0) throw "At 1 must be a sound";
      const mixed = mix(this.channels, [[ends.toLow, toLow, 1 - progress, "toLow"], [ends.toHigh, toHigh, progress, "toHigh"]]);
      this.channels = mixed.channels;
      return { result: mixed.result as Blended<A, B> };
    }
    this.channels = undefined;
    return { result: blend(toLow, toHigh, progress) as Blended<A, B> };
  }

  display(row: Partial<Row<A, B>>, output?: Result<A, B>) {
    const { progress } = row, given = local(row), { toLow, toHigh } = given, result = output?.result, error = nodeError();
    if (!Array.isArray(toLow) && !Array.isArray(toHigh)) return scalePanel(["progress", progress], ["toLow", toLow], ["toHigh", toHigh], ["result", result, error], result === undefined ? undefined : progress);
    const [low, high] = names.map(name =>
      (plugged(name) ? readout(given[name], { color: "cable" }).width(width) : field(name, { step: 1 })).ports({ input: name }));
    const four = size(toLow) === 4 || size(toHigh) === 4;
    return plate(passage(["progress", progress], ["result", result, error], width), low, !four && course([toLow, toHigh, result]), high);
  }
}
