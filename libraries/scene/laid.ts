import type { Bounds, Transform, Vector2, Vector3 } from "@gemma/core";
import { points, vector } from "@gemma/core/internal.ts";
import { columnIn, fading, floats, looseness, middlesOf, snugOf, toldOf, type Held } from "./dots.ts";
import { joinedOnCard, row, spotsOnCard } from "./on-card.ts";
import { product, rowOf, rowsOf, spanOf } from "./recipe.ts";
import { three } from "@gemma/graphics/matrices.ts";
import { fromRecord, isColumn, type Column, type Data } from "@gemma/graphics/pass.ts";
import { boxAround } from "./moved.ts";
import { sixOf } from "./surface.ts";
import { eachName, isTable, type Frames, type Listed, type Settled } from "./places.ts";

interface Sizes { readonly least: number; readonly widest: number; readonly longest: number; readonly spans?: readonly Vector2[] }
interface Drawn<T = Data> { readonly spots: T; readonly faint: boolean; readonly clear: boolean }
type Span = (box: Bounds | null, position?: Float32Array) => Bounds | null;
export type Laid = LaidHere | LaidOnCard;
export type Seats = Listed | Frames;
const { abs, hypot, max, min, sqrt } = Math, spotted = points({ spots: vector(4) });

function sizesIn(rows: Float64Array): Sizes {
  let least = Infinity, widest = 0, longest = 0;
  for (let at = 0; at < rows.length; at += row) {
    const a = rows[at], b = rows[at + 1], c = rows[at + 2], d = rows[at + 4], e = rows[at + 5], f = rows[at + 6], g = rows[at + 8], h = rows[at + 9], i = rows[at + 10];
    const u = b * f - c * e, v = c * d - a * f, w = a * e - b * d, area = u * u + v * v + w * w;
    least = min(least, area), widest = max(widest, area), longest = max(longest, a * a + b * b + c * c, d * d + e * e + f * f, g * g + h * h + i * i);
  }
  return { least: least ** 0.25, widest: widest ** 0.25, longest: sqrt(longest) };
}

export class LaidHere {
  #drawn?: Drawn; #sizes?: Sizes;
  readonly onCard = false;
  readonly loose = false;
  readonly rows: Float64Array;
  constructor(rows: Float64Array) { this.rows = rows; }
  get drawn() {
    if (this.#drawn) return this.#drawn;
    const { rows } = this, spots = new Float32Array(new SharedArrayBuffer(4 * rows.length));
    let faint = false, clear = true;
    spots.set(rows);
    for (let at = 3; at < rows.length; at += row) {
      faint ||= rows[at] < 1;
      clear &&= rows[at] < 1;
    }
    return this.#drawn = { spots, faint, clear };
  }
  get sizes() { return this.#sizes ??= sizesIn(this.rows); }
  span(box: Bounds | null, position?: Float32Array) { return spanOf(box, this.rows, position); }
}

class LaidOnCard {
  #rows?: Float64Array; #drawn?: Drawn<Column>; #sizes?: Sizes;
  readonly #draw: () => Drawn<Column>;
  readonly #size: () => Sizes;
  readonly onCard = true;
  readonly loose: boolean;
  readonly span: Span;
  constructor(draw: () => Drawn<Column>, size: () => Sizes, span: Span, loose: boolean) {
    this.#draw = draw;
    this.#size = size;
    this.span = span;
    this.loose = loose;
  }
  get drawn() { return this.#drawn ??= this.#draw(); }
  get sizes() { return this.#sizes ??= this.#size(); }
  get rows() { return this.#rows ??= Float64Array.from(this.drawn.spots.read()); }
  get table() {
    const { spots } = this.drawn;
    return fromRecord(spotted, { length: spots.length / 4, spots });
  }
}

interface Scaling extends Sizes { readonly spans: readonly Vector2[] }
const even = (least: number, widest: number, spans: readonly Vector2[] = three((): Vector2 => [least, widest])): Scaling => ({ least, widest, spans, longest: max(...spans.flat().map(abs)) });
const scalings = new WeakMap<Held, Scaling>();
function scaling(scale: Held | null, count: number) {
  if (!scale) return even(1, 1);
  let made = scalings.get(scale);
  if (!made) scalings.set(scale, made = isColumn(scale) ? even(toldOf(scale)?.least ?? 0, toldOf(scale)?.widest ?? 1, toldOf(scale)?.spans) : scaled(scale, count));
  return made;
}
export function spanned(spans: readonly Vector2[]) {
  const near = ([low, high]: Vector2) => low < 0 && high > 0 ? 0 : min(abs(low), abs(high)), far = ([low, high]: Vector2) => max(abs(low), abs(high)), [x, y] = spans;
  return even(sqrt(near(x) * near(y)), sqrt(far(x) * far(y)), spans);
}
const slack = 4, worn = (column: Held): column is Column => looseness(column) >= slack;
export const loosened = (column: Held) => worn(column) ? 1 : looseness(column) + 1;
export const boxIn = (places: Settled) => worn(columnIn(places, "position") as Held) ? snugOf(places) : middlesOf(places);
export const sizeIn = (scale: Held, count: number) => worn(scale) ? spanned(sixOf(boxAround(scale).read())) : scaling(scale, count);
function scaled(scale: Float64Array, count: number) {
  const wide = scale.length / count, spans = three((): [number, number] => [Infinity, -Infinity]);
  let least = Infinity, widest = 0;
  for (let at = 0; at < scale.length; at += wide) {
    for (let k = 0; k < 3; k++) {
      const n = scale[at + min(k, wide - 1)], size = n === n ? n : 1;
      if (size < spans[k][0]) spans[k][0] = size;
      if (size > spans[k][1]) spans[k][1] = size;
    }
    const area = abs(scale[at] * scale[at + min(1, wide - 1)]);
    if (area > 0 && area < least) least = area;
    if (area > widest) widest = area;
  }
  return even(sqrt(least), sqrt(widest), spans);
}

function placed(places: Listed, hold: Vector3) {
  const { length: count } = places, columns = eachName(name => columnIn(places, name));
  const laid: LaidOnCard = new LaidOnCard(
    () => ({ spots: spotsOnCard(eachName(name => columns[name] && floats(columns[name])), count, hold), ...fading(columns.opacity) }),
    () => scaling(columns.scale, count),
    box => {
      if (!box) return null;
      const { spans = [] } = laid.sizes, ends = box.map((end, k) => end.map(n => n - hold[k]));
      const round = hypot(...ends.map((end, k) => max(...end.map(abs)) * max(...spans[k].map(abs))));
      const reach = three((k): Vector2 => {
        if (columns.rotation) return [-round, round];
        const all = ends[k].flatMap(n => spans[k].map(size => size * n));
        return [min(...all), max(...all)];
      }), middles = middlesOf(places);
      return three(k => [middles[k][0] + reach[k][0], middles[k][1] + reach[k][1]]);
    },
    [columns.position, columns.rotation, columns.scale].some(looseness),
  );
  return laid;
}

export function joined(outer: Laid, inner: Laid): Laid {
  if (!outer.onCard && !inner.onCard) return new LaidHere(product(outer.rows, inner.rows));
  return new LaidOnCard(
    () => {
      const [one, two] = [outer.drawn, inner.drawn];
      return { spots: joinedOnCard(one.spots, two.spots), faint: one.faint || two.faint, clear: one.clear || two.clear };
    },
    () => {
      const [one, two] = [outer.sizes, inner.sizes], longest = one.longest * two.longest;
      return { least: one.least * two.least, widest: longest, longest };
    },
    box => outer.span(inner.span(box)),
    outer.loose || inner.loose,
  );
}

export const placement = (transform: Transform) => new LaidHere(rowOf(transform));
export const isOnCard = (places: Seats): places is Listed => isTable(places) && isColumn(columnIn(places, "position"));
const laidAt = (places: Seats, hold: Vector3): Laid => isOnCard(places) ? placed(places, hold) : new LaidHere(rowsOf(places as Settled | Frames, hold));

export class Recipe<Base extends object> {
  #laid: Laid | (() => Laid);
  readonly base: Base;
  readonly each: number;
  readonly count: number;
  readonly places: readonly Seats[];
  readonly onCard: boolean;
  constructor(base: Base, each: number, count: number, lay: () => Laid, places: readonly Seats[] = [], onCard = false) {
    this.base = base;
    this.each = each;
    this.count = count;
    this.places = places;
    this.onCard = onCard;
    this.#laid = lay;
  }
  get laid() {
    if (typeof this.#laid === "function") this.#laid = this.#laid();
    return this.#laid;
  }
  get held(): readonly object[] {
    if (!this.onCard) return [this.base];
    const { laid } = this;
    return [this.base, ...laid.onCard ? [laid.table] : [], ...this.places.filter(isTable)];
  }
}

export function recipeFor<Base extends object>(original: Base, inner: Recipe<Base> | null | undefined, places: Seats, anchor: () => Vector3, own?: Transform) {
  const each = inner?.count ?? 1, lay = () => [laidAt(places, anchor()), own && placement(own), inner?.laid].filter(laid => laid !== undefined).reduceRight((within, laid) => joined(laid, within));
  return new Recipe(inner?.base ?? original, each, places.length * each, lay, [places, ...inner?.places ?? []], isOnCard(places) || !!inner?.onCard);
}
