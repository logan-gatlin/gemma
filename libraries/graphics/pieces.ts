import { array, number, string, struct, vector, type ValueOf, type Vector2, type Vector3, type Vector4 } from "@gemma/core";
import { drawing, frozen, gathered, lookOf, mapped, partsOf, type Drawing, type Look, type Part } from "./drawing.ts";
import { typeset, type Printed } from "./typeset.ts";
import type { Contour, Knot, Path } from "./knots.ts";

const range = vector(2);
const type = array(struct({
  id: string(), index: number(), order: number(), position: vector(2), drawing: drawing(),
  text: string(), characters: range, words: range, lines: range,
}, "text piece"));
export const pieces = () => type;
export type Piece = ValueOf<typeof type>[number];
export type Unit = keyof typeof units;
interface Standing { readonly position: Vector2 | Vector3; readonly drawing: Drawing }
type Layout = ReturnType<typeof typeset>;
interface Cut {
  readonly text: string; readonly position: Vector2; readonly path: Path; readonly placed: readonly Contour[]; readonly span: readonly number[];
  at: readonly number[]; piece: Piece | null;
}
export interface Kept { rows?: Map<string, readonly Cut[]>; fill?: Vector4 }

const { round } = Math, { freeze } = Object;
const tidy = (n: number) => round(n * 1e6) / 1e6 || 0;
const placed = ({ position: [x, y], drawing }: Standing) => mapped(drawing, [1, 0, 0, 1, x, y]).layers;

export const units = { Letters: "character", Words: "word", Lines: "line" } as const;

export const groups = (letters: readonly Printed[], by: Unit) => [...Map.groupBy(letters, letter => letter[units[by]]).values()];

function cutRow(letters: readonly Printed[], by: Unit, unit: number, content: string): Cut[] {
  return groups(letters, by).map(group => {
    const first = group[0], last = group[group.length - 1], x = tidy((first.x + last.x + last.width) / 2), y = tidy(first.y), own: Contour[] = [], placed: Contour[] = [];
    for (const letter of group) for (const { outline, x: right, y: up } of letter.glyphs) {
      const dx = letter.x + right - x, dy = letter.y + up - y;
      for (const { closed, knots } of outline.contours) {
        const here: Knot[] = [], there: Knot[] = [];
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
      text: content.slice(first.start, last.end), position: freeze([x, y]), path: freeze({ contours: freeze(own) }), placed, at: [], piece: null,
      span: [first.character, last.character, first.word, last.word].map((n, i) => n - (i < 2 ? letters[0].character : letters[0].word)),
    };
  });
}

export function compose({ lines, rows, letters, unit }: Layout, by: Unit, fill: Vector4, kept: Kept = {}) {
  const old = kept.rows, seen = new Map<string, number>(), elements: Piece[] = [], contours: Contour[] = [];
  const now = kept.rows = new Map<string, readonly Cut[]>();
  const ink = kept.fill = kept.fill?.every((n, i) => n === fill[i]) ? kept.fill : freeze<Vector4>([...fill]);
  const all = rows.map(({ key, from, to }, i) => {
    const own = by + " " + key, parts = now.get(own) ?? old?.get(own) ?? cutRow(letters.slice(from, to), by, unit, lines[i]);
    now.set(own, parts);
    return { parts, first: letters[from] };
  });
  const count = all.reduce((sum, { parts }) => sum + parts.length, 0);
  for (const { parts, first } of all) for (const part of parts) {
    const { text, position, path, placed, span: [a, b, c, d], piece } = part, order = elements.length, before = seen.get(text) ?? 0;
    const at = [before, order, count, first.character, first.word, first.line], drawn = piece?.drawing.layers[0].fill === ink, same = drawn && at.every((n, i) => n === part.at[i]);
    const made = same ? piece : frozen<Piece>({
      id: text + "#" + before, index: count > 1 ? order / (count - 1) : 0, order, position,
      drawing: drawn ? piece.drawing : { layers: [{ path, fill: ink }] }, text,
      characters: [first.character + a, first.character + b], words: [first.word + c, first.word + d], lines: [first.line, first.line],
    });
    part.at = at, part.piece = made;
    seen.set(text, before + 1);
    elements.push(made);
    for (const contour of placed) contours.push(contour);
  }
  return { elements, path: freeze({ contours: freeze(contours) }) };
}

export const cut = (layout: Layout, by: Unit, fill: Vector4) => compose(layout, by, fill).elements;

export const silhouette = (elements: readonly Standing[]) => gathered(elements.flatMap(placed).flatMap(({ path }) => partsOf(path)));

const flat = (look: Look): look is Look & { readonly fill: Vector4 } => Array.isArray(look.fill) && !look.stroke;

export function assemble(elements: readonly Standing[]): Drawing {
  const layers: (Look & { readonly path: Part[] })[] = [];
  for (const layer of elements.flatMap(placed)) {
    const last = layers.at(-1), path = partsOf(layer.path), look = lookOf(layer);
    if (flat(look) && !look.fill[3]) continue;
    if (last && flat(last) && flat(look) && last.fill.every((n, i) => n === look.fill[i])) last.path.push(...path);
    else layers.push({ path: [...path], ...look });
  }
  return { layers };
}

let example: readonly Piece[] | undefined;
export const specimen = () => example ??= cut(typeset({
  text: "Aa Bb\nCc Dd", size: 168, weight: "Medium", align: "Center", position: [0, 0], tracking: 0, leading: 1.25,
}), "Letters", [0.12, 0.16, 0.16, 1]);
