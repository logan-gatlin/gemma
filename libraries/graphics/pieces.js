import { array, number, string, struct, vector } from "@gemma/core";
import { drawing, joined, partsOf, transform } from "./drawing.js";
import { typeset } from "./typeset.js";

const range = vector(2);
const type = array(struct({
  id: string(), index: number(), order: number(), position: vector(2), drawing: drawing(),
  text: string(), characters: range, words: range, lines: range,
}, "text piece"));
export const pieces = () => type;

const { round } = Math;
const tidy = n => round(n * 1e6) / 1e6 || 0;
export const tidied = ({ contours }) => ({ contours: contours.map(({ closed, knots }) => ({ closed, knots: knots.map(knot => knot.map(tidy)) })) });
const placed = ({ position: [x, y], drawing }) => transform(drawing, [1, 0, 0, 1, x, y]).layers;

export const units = { Characters: "character", Words: "word", Lines: "line" };

export const groups = (letters, by) => [...Map.groupBy(letters, letter => letter[units[by]]).values()];

export function cut({ lines, letters, unit }, by, fill) {
  const all = groups(letters, by), seen = new Map();
  return all.map((group, i) => {
    const first = group[0], last = group.at(-1), x = tidy((first.x + last.x + last.width) / 2), y = tidy(first.y);
    const text = lines[first.row].slice(first.start, last.end), before = seen.get(text) ?? 0;
    seen.set(text, before + 1);
    const contours = group.flatMap(letter => letter.glyphs.flatMap(glyph =>
      transform(glyph.outline, [unit, 0, 0, unit, letter.x + glyph.x - x, letter.y + glyph.y - y]).contours));
    return {
      id: text + "#" + before, index: all.length > 1 ? i / (all.length - 1) : 0, order: i, position: [x, y],
      drawing: { layers: [{ path: tidied({ contours }), fill }] }, text,
      characters: [first.character, last.character], words: [first.word, last.word], lines: [first.line, last.line],
    };
  });
}

export const silhouette = elements => joined(elements.flatMap(placed).flatMap(({ path }) => partsOf(path)));

const flat = ({ fill, stroke }) => Array.isArray(fill) && !stroke;

export function assemble(elements) {
  const layers = [];
  for (const layer of elements.flatMap(placed)) {
    if (flat(layer) && !layer.fill[3]) continue;
    const last = layers.at(-1), path = partsOf(layer.path);
    if (last && flat(last) && flat(layer) && last.fill.every((n, i) => n === layer.fill[i])) last.path.push(...path);
    else layers.push({ ...layer, path: [...path] });
  }
  return { layers };
}

let example;
export const specimen = () => example ??= cut(typeset({
  text: "Aa Bb\nCc Dd", size: 168, weight: "Medium", align: "Center", position: [0, 0], tracking: 0, leading: 1.25,
}), "Characters", [0.12, 0.16, 0.16, 1]);
