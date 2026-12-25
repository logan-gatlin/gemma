import { array, number, string, struct, vector } from "@gemma/core";
import { drawing, frozen, gathered, lookOf, mapped, partsOf } from "./drawing.js";
import { typeset } from "./typeset.js";

const range = vector(2);
const type = array(struct({
  id: string(), index: number(), order: number(), position: vector(2), drawing: drawing(),
  text: string(), characters: range, words: range, lines: range,
}, "text piece"));
export const pieces = () => type;

const { round } = Math, { freeze } = Object;
const tidy = n => round(n * 1e6) / 1e6 || 0;
const placed = ({ position: [x, y], drawing }) => mapped(drawing, [1, 0, 0, 1, x, y]).layers;

export const units = { Letters: "character", Words: "word", Lines: "line" };

export const groups = (letters, by) => [...Map.groupBy(letters, letter => letter[units[by]]).values()];

function cutRow(letters, by, unit, content) {
  return groups(letters, by).map(group => {
    const first = group[0], last = group.at(-1), x = tidy((first.x + last.x + last.width) / 2), y = tidy(first.y), own = [], placed = [];
    for (const letter of group) for (const { outline, x: right, y: up } of letter.glyphs) {
      const dx = letter.x + right - x, dy = letter.y + up - y;
      for (const { closed, knots } of outline.contours) {
        const here = [], there = [];
        for (const knot of knots) {
          const u = tidy(unit * knot[0] + dx), v = tidy(unit * knot[1] + dy);
          const a = tidy(unit * knot[2]), b = tidy(unit * knot[3]), c = tidy(unit * knot[4]), d = tidy(unit * knot[5]);
          here.push(freeze([u, v, a, b, c, d]));
          there.push(freeze([tidy(u + x), tidy(v + y), a, b, c, d]));
        }
        own.push(freeze({ closed, knots: freeze(here) })), placed.push(freeze({ closed, knots: freeze(there) }));
      }
    }
    return {
      text: content.slice(first.start, last.end), position: freeze([x, y]), path: freeze({ contours: freeze(own) }), placed, at: null, piece: null,
      span: [first.character, last.character, first.word, last.word].map((n, i) => n - (i < 2 ? letters[0].character : letters[0].word)),
    };
  });
}

export function compose({ lines, rows, letters, unit }, by, fill, kept = {}) {
  const old = kept.rows, seen = new Map(), elements = [], contours = [];
  kept.rows = new Map();
  if (!kept.fill?.every((n, i) => n === fill[i])) kept.fill = freeze([...fill]);
  const all = rows.map(({ key, from, to }, i) => {
    const own = by + " " + key, parts = kept.rows.get(own) ?? old?.get(own) ?? cutRow(letters.slice(from, to), by, unit, lines[i]);
    kept.rows.set(own, parts);
    return { parts, first: letters[from] };
  });
  const count = all.reduce((sum, { parts }) => sum + parts.length, 0);
  for (const { parts, first } of all) for (const part of parts) {
    const { text, position, path, placed, span: [a, b, c, d], piece } = part, order = elements.length, before = seen.get(text) ?? 0;
    const at = [before, order, count, first.character, first.word, first.line], drawn = piece?.drawing.layers[0].fill === kept.fill;
    if (!drawn || at.some((n, i) => n !== part.at[i])) {
      part.at = at;
      part.piece = frozen({
        id: text + "#" + before, index: count > 1 ? order / (count - 1) : 0, order, position,
        drawing: drawn ? piece.drawing : { layers: [{ path, fill: kept.fill }] }, text,
        characters: [first.character + a, first.character + b], words: [first.word + c, first.word + d], lines: [first.line, first.line],
      });
    }
    seen.set(text, before + 1);
    elements.push(part.piece);
    for (const contour of placed) contours.push(contour);
  }
  return { elements, path: freeze({ contours: freeze(contours) }) };
}

export const cut = (layout, by, fill) => compose(layout, by, fill).elements;

export const silhouette = elements => gathered(elements.flatMap(placed).flatMap(({ path }) => partsOf(path)));

const flat = ({ fill, stroke }) => Array.isArray(fill) && !stroke;

export function assemble(elements) {
  const layers = [];
  for (const layer of elements.flatMap(placed)) {
    const last = layers.at(-1), path = partsOf(layer.path), look = lookOf(layer);
    if (flat(look) && !look.fill[3]) continue;
    if (last && flat(last) && flat(look) && last.fill.every((n, i) => n === look.fill[i])) last.path.push(...path);
    else layers.push({ path: [...path], ...look });
  }
  return { layers };
}

let example;
export const specimen = () => example ??= cut(typeset({
  text: "Aa Bb\nCc Dd", size: 168, weight: "Medium", align: "Center", position: [0, 0], tracking: 0, leading: 1.25,
}), "Letters", [0.12, 0.16, 0.16, 1]);
