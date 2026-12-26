import type { Vector2 } from "@gemma/core";
import { font, type Font, type Glyph, type Weight } from "./font.ts";
import type { Path } from "./knots.ts";

export interface Letter { readonly cluster: number; readonly start: number; readonly end: number; readonly x: number; width: number; readonly glyphs: { readonly glyph: number; readonly x: number; readonly y: number }[]; missing: string | null }
export type Align = "Left" | "Center" | "Right";
interface Text { readonly text: string; readonly size: number; readonly leading: number; readonly tracking: number; readonly align: Align; readonly weight: Weight; readonly position: Vector2 }
interface Row { readonly letters: readonly Letter[]; readonly printed: readonly boolean[]; readonly last: number }
interface Line { readonly y: number; readonly left: number; readonly right: number; readonly from: number; readonly to: number; readonly key: string }
export interface Printed {
  readonly character: number; readonly word: number; readonly line: number; readonly row: number; readonly start: number; readonly end: number;
  readonly x: number; readonly y: number; readonly width: number; readonly glyphs: readonly { readonly outline: Path; readonly x: number; readonly y: number }[];
}
const { max } = Math;

const characters = new Intl.Segmenter("en", { granularity: "grapheme" });
const lineBreak = /\r\n|[\n\v\f\r\u0085\u2028\u2029]/u;
const space = /^\s$/u, unseen = /[\p{Default_Ignorable_Code_Point}\p{Cc}]/u;
const between = /^[^\S\u00a0\u2007\u202f\ufeff]/u;
const scripts = Object.entries({ latn: /\p{Script=Latin}/u, cyrl: /\p{Script=Cyrillic}/u, grek: /\p{Script=Greek}/u });

export function shape(face: Font, line: string) {
  const parts = Array.from(characters.segment(line)), glyphs: Glyph[] = [], blank = face.glyph(" ") ?? 0;
  let script = "latn";
  parts.forEach(({ segment }, cluster) => {
    let boxed = false;
    for (const character of segment.length > 1 ? segment.normalize("NFC") : segment) {
      script = scripts.find(([, letters]) => letters.test(character))?.[0] ?? script;
      const add = (glyph: number, options?: Partial<Glyph>) => glyphs.push({ glyph, cluster, part: cluster, script, ...options });
      const own = face.glyph(character), wanted = own === undefined ? [...character.normalize("NFD")].map(face.glyph) : [own];
      const found = wanted.filter(glyph => glyph !== undefined), missing = found.length < wanted.length;
      if (character === "\t") add(blank, { width: 4 * face.width(blank) });
      else if (unseen.test(character)) missing || add(found[0], { hidden: true });
      else if (!missing) for (const glyph of found) add(glyph);
      else if (space.test(character)) add(blank, character === "\u3000" ? { width: face.em } : {});
      else if (!boxed) {
        add(0, { missing: segment });
        boxed = true;
      }
    }
  });
  const shaped = face.shape(glyphs), ends = parts.map(({ index, segment }) => index + segment.length), letters: Letter[] = [];
  for (const { part, cluster } of glyphs) ends[cluster] = max(ends[cluster], ends[part]);
  for (const { glyph, cluster, pen, x, y, width, missing } of shaped) {
    let letter = letters.at(-1);
    if (letter?.cluster !== cluster) letters.push(letter = { cluster, start: parts[cluster].index, end: ends[cluster], x: pen, width: 0, glyphs: [], missing: null });
    letter.width = max(letter.width, pen + width - letter.x);
    letter.glyphs.push({ glyph, x: x - letter.x, y });
    letter.missing ??= missing ?? null;
  }
  return letters;
}

const MOST = 1e5, held = { now: new Map<string, Row>(), past: new Map<string, Row>(), size: 0 };
function rowOf(weight: Weight, face: Font, content: string) {
  const key = weight + content;
  let row = held.now.get(key) ?? held.past.get(key);
  if (!row) {
    const letters = shape(face, content), printed = letters.map(({ glyphs }) => glyphs.some(({ glyph }) => face.outline(glyph).contours.length));
    row = { letters, printed, last: printed.lastIndexOf(true) };
  }
  if (!held.now.has(key)) {
    if (held.size > MOST) held.past = held.now, held.now = new Map(), held.size = 0;
    held.now.set(key, row), held.size += content.length + 1;
  }
  return row;
}

export function typeset({ text, size, leading, tracking, align, weight, position: [x, y] }: Text) {
  const face = font(weight), em = max(0, size), unit = em / face.em, cap = face.capHeight * unit;
  const step = leading * em, extra = tracking / 1000 * em, lines = text.split(lineBreak);
  const rows: Line[] = [], letters: Printed[] = [], missing = new Set<string>();
  const first = y + (step * (lines.length - 1) - cap) / 2;
  let word = -1, line = 0;
  lines.forEach((content, i) => {
    const { letters: row, printed, last } = rowOf(weight, face, content), baseline = first - step * i, from = letters.length;
    const width = last < 0 ? 0 : (row[last].x + row[last].width) * unit + last * extra;
    const left = x - width * { Left: 0, Center: 0.5, Right: 1 }[align];
    let apart = true;
    row.forEach((letter, k) => {
      if (!printed[k]) {
        apart ||= between.test(content.slice(letter.start, letter.end));
        return;
      }
      if (apart) word++;
      apart = false;
      if (letter.missing) missing.add(letter.missing);
      letters.push({
        character: letters.length, word, line, row: i, start: letter.start, end: letter.end,
        x: left + letter.x * unit + k * extra, y: baseline, width: letter.width * unit,
        glyphs: letter.glyphs.map(({ glyph, x, y }) => ({ outline: face.outline(glyph), x: x * unit, y: y * unit })),
      });
    });
    rows.push({ y: baseline, left, right: left + width, from, to: letters.length, key: `${weight} ${unit} ${extra} ${left} ${baseline} ${content}` });
    if (last >= 0) line++;
  });
  return { lines, rows, letters, unit, cap, small: face.xHeight * unit, missing: [...missing] };
}
