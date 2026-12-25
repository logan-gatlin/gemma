import { createPoints, vector } from "@gemma/core";
import { columnIn, floats, middlesOf, toldOf } from "./dots.js";
import { joinedOnCard, row, spotsOnCard } from "./on-card.js";
import { product, rowOf, rowsOf, spanOf } from "./recipe.js";

const { abs, hypot, max, min, sqrt } = Math, names = ["position", "rotation", "scale", "color", "opacity"];

function sizesIn(rows) {
  let least = Infinity, widest = 0, longest = 0;
  for (let at = 0; at < rows.length; at += row) {
    const a = rows[at], b = rows[at + 1], c = rows[at + 2], d = rows[at + 4], e = rows[at + 5], f = rows[at + 6], g = rows[at + 8], h = rows[at + 9], i = rows[at + 10];
    const u = b * f - c * e, v = c * d - a * f, w = a * e - b * d, area = u * u + v * v + w * w;
    least = min(least, area), widest = max(widest, area), longest = max(longest, a * a + b * b + c * c, d * d + e * e + f * f, g * g + h * h + i * i);
  }
  return { least: least ** 0.25, widest: widest ** 0.25, longest: sqrt(longest) };
}

export class Laid {
  #drawn; #sizes;
  constructor(rows) { this.rows = rows; }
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
  span(box, position) { return spanOf(box, this.rows, position); }
}

class LaidOnCard {
  #rows; #drawn; #sizes;
  onCard = true;
  constructor(draw, size, span) { Object.assign(this, { draw, size, span }); }
  get drawn() { return this.#drawn ??= this.draw(); }
  get sizes() { return this.#sizes ??= this.size(); }
  get rows() { return this.#rows ??= Float64Array.from(this.drawn.spots.read()); }
  get table() {
    const { spots } = this.drawn;
    return createPoints({ spots: vector(4) }, { spots }, spots.length / 4);
  }
}

const even = (least, widest) => ({ least, widest, longest: widest, spans: Array(3).fill([least, widest]) });
function scaling(scale, count) {
  if (!scale) return even(1, 1);
  if (scale.desk) return even(toldOf(scale)?.least ?? 0, toldOf(scale)?.widest ?? 1);
  const wide = scale.length / count, spans = Array.from({ length: 3 }, () => [Infinity, -Infinity]);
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
  return { least: sqrt(least), widest: sqrt(widest), longest: max(...spans.flat().map(abs)), spans };
}

function fading(opacity) {
  if (!opacity) return { faint: false, clear: false };
  return opacity.desk ? { faint: true, clear: false, ...toldOf(opacity) } : { faint: opacity.some(n => n < 1), clear: opacity.every(n => n < 1) };
}

function placed(places, hold) {
  const { length: count } = places, columns = Object.fromEntries(names.map(name => [name, columnIn(places, name)]));
  const laid = new LaidOnCard(
    () => ({ spots: spotsOnCard(Object.fromEntries(names.map(name => [name, columns[name] && floats(columns[name])])), count, hold), ...fading(columns.opacity) }),
    () => scaling(columns.scale, count),
    box => {
      if (!box) return null;
      const { spans } = laid.sizes, ends = box.map((end, k) => end.map(n => n - hold[k]));
      const round = hypot(...ends.map((end, k) => max(...end.map(abs)) * max(...spans[k].map(abs))));
      const reach = columns.rotation ? Array(3).fill([-round, round]) : ends.map((end, k) => {
        const all = end.flatMap(n => spans[k].map(size => size * n));
        return [min(...all), max(...all)];
      });
      return middlesOf(places).map(([low, high], k) => [low + reach[k][0], high + reach[k][1]]);
    },
  );
  return laid;
}

export function joined(outer, inner) {
  if (!outer.onCard && !inner.onCard) return new Laid(product(outer.rows, inner.rows));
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
  );
}

export const placement = transform => new Laid(rowOf(transform));
export const isOnCard = places => !!places.points && !!columnIn(places, "position").desk;
const laidAt = (places, hold) => isOnCard(places) ? placed(places, hold) : new Laid(rowsOf(places, hold));

export class Recipe {
  #lay; #laid;
  constructor(base, each, count, lay, places = [], onCard = false) {
    Object.assign(this, { base, each, count, places, onCard });
    this.#lay = lay;
  }
  get laid() {
    this.#laid ??= this.#lay();
    this.#lay = null;
    return this.#laid;
  }
  get held() { return [this.base, ...this.onCard ? [this.laid.table, ...this.places.filter(({ points }) => points)] : []]; }
}

export function recipeFor(original, inner, places, anchor, own) {
  const each = inner?.count ?? 1, lay = () => [laidAt(places, anchor()), own && placement(own), inner?.laid].filter(Boolean).reduceRight((within, laid) => joined(laid, within));
  return new Recipe(inner?.base ?? original, each, places.length * each, lay, [places, ...inner?.places ?? []], isOnCard(places) || !!inner?.onCard);
}
